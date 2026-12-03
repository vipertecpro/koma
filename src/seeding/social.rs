//! Track A: hashtags, reactions and saved posts for the seeded posts (docs/13).
//!
//! Tags come from the posts' own text, read by `hashtags::parse`, so seeded tags are exactly
//! what publishing those posts would have stored. Reactions are skewed the way attention is: most
//! posts get a few, a busy one gets dozens. Every number comes from the seed, so two runs match.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::Rng;
use super::posts::unit;
use crate::actions::{hashtags, reactions};

pub struct Report {
    pub tags: u64,
    pub tagged: u64,
    pub reactions: u64,
    pub saves: u64,
}

/// How often each reaction is chosen, in `reactions::KINDS` order: ドキドキ most, ゴゴゴ least.
const WEIGHTS: [u64; 6] = [30, 20, 16, 16, 10, 8];

/// The demo fan saves this many posts, so `/saved` has something to show.
const DEMO_SAVES: u64 = 6;

pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query(
            "TRUNCATE post_hashtags, hashtags, post_reactions, post_reaction_counts, comment_reactions, \
             comment_reaction_counts, saved_posts RESTART IDENTITY",
        )
        .statement()
        .await?;

    #[derive(db::FromRow)]
    struct SeededPost {
        id: i64,
        user_id: i64,
        body: String,
        live: bool,
    }
    let posts = db::query!("SELECT id, user_id, body, removed_at IS NULL AS live FROM posts ORDER BY id")
        .select_as::<SeededPost>()
        .await?;
    #[derive(db::FromRow)]
    struct SeededComment {
        id: i64,
        user_id: i64,
    }
    let comments = db::query!("SELECT id, user_id FROM comments WHERE removed_at IS NULL ORDER BY id")
        .select_as::<SeededComment>()
        .await?;

    // Tags: ids in name order, so the same posts always give the same ids.
    let mut names: BTreeMap<String, u64> = BTreeMap::new();
    let mut per_post: Vec<(i64, Vec<String>)> = Vec::new();
    for post in &posts {
        let tags = hashtags::parse(&post.body);
        for tag in &tags {
            names.insert(tag.clone(), 0);
        }
        if !tags.is_empty() {
            per_post.push((post.id, tags));
        }
    }
    let mut tag_rows = String::new();
    for (id, (name, slot)) in names.iter_mut().enumerate() {
        *slot = id as u64 + 1;
        let _ = writeln!(tag_rows, "{}\t{name}", *slot);
    }
    let mut tagged_rows = String::new();
    for (post_id, tags) in &per_post {
        for tag in tags {
            let _ = writeln!(tagged_rows, "{}\t{post_id}", names[tag]);
        }
    }

    let mut rng = Rng::new(seed ^ 0x7A65_4E5A);
    let users = users.max(1);
    let pick_kind = |rng: &mut Rng| {
        let mut roll = rng.below(WEIGHTS.iter().sum());
        for (kind, weight) in reactions::KINDS.iter().zip(WEIGHTS) {
            if roll < weight {
                return *kind;
            }
            roll -= weight;
        }
        reactions::KINDS[0]
    };

    // Reactions on live posts and comments, never by their own author, each fan once.
    let mut post_reactions = String::new();
    let mut reactors: Vec<u64> = Vec::new();
    for post in posts.iter().filter(|post| post.live) {
        let count = match post.id % 499 == 0 {
            true => 40 + rng.below(80),
            false => ((users.min(40) as f64) * unit(&mut rng).powi(3)).round() as u64,
        };
        pick_reactors(&mut rng, &mut reactors, count, users, post.user_id as u64);
        for user in &reactors {
            let _ = writeln!(post_reactions, "{}\t{user}\t{}", post.id, pick_kind(&mut rng));
        }
    }
    let mut comment_reactions = String::new();
    for comment in &comments {
        let count = ((users.min(12) as f64) * unit(&mut rng).powi(4)).round() as u64;
        pick_reactors(&mut rng, &mut reactors, count, users, comment.user_id as u64);
        for user in &reactors {
            let _ = writeln!(comment_reactions, "{}\t{user}\t{}", comment.id, pick_kind(&mut rng));
        }
    }

    // Saves: about a fan in four keeps a few posts; the demo fan keeps six.
    let live: Vec<i64> = posts.iter().filter(|post| post.live).map(|post| post.id).collect();
    let mut saves = String::new();
    if !live.is_empty() {
        for user in 1..=users {
            let count = match user == 1 {
                true => DEMO_SAVES,
                false if rng.chance(0.25) => 1 + rng.below(8),
                false => 0,
            };
            let mut chosen: Vec<i64> = Vec::new();
            for _ in 0..count {
                let post = live[rng.below(live.len() as u64) as usize];
                if !chosen.contains(&post) {
                    chosen.push(post);
                    let _ = writeln!(saves, "{user}\t{post}\t{}", rng.below(30 * 86_400));
                }
            }
        }
    }

    let mut native = connection.acquire().await?;
    for (statement, data) in [
        (
            "CREATE TEMP TABLE seeded_tags (id bigint, name text) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_tags FROM STDIN", Some(&tag_rows)),
        (
            "INSERT INTO hashtags (id, name, created_at) SELECT id, name, now() FROM seeded_tags",
            None,
        ),
        (
            "SELECT setval('hashtags_id_seq', greatest((SELECT max(id) FROM hashtags), 1))",
            None,
        ),
        ("DROP TABLE seeded_tags", None),
        (
            "CREATE TEMP TABLE seeded_tagged (hashtag_id bigint, post_id bigint) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_tagged FROM STDIN", Some(&tagged_rows)),
        (
            "INSERT INTO post_hashtags (hashtag_id, post_id, created_at) \
             SELECT t.hashtag_id, t.post_id, p.created_at FROM seeded_tagged t JOIN posts p ON p.id = t.post_id",
            None,
        ),
        ("DROP TABLE seeded_tagged", None),
        (
            "CREATE TEMP TABLE seeded_reactions (subject_id bigint, user_id bigint, kind text) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_reactions FROM STDIN", Some(&post_reactions)),
        (
            "INSERT INTO post_reactions (post_id, user_id, kind, created_at) \
             SELECT r.subject_id, r.user_id, r.kind, p.created_at + (now() - p.created_at) / 3 \
             FROM seeded_reactions r JOIN posts p ON p.id = r.subject_id \
             WHERE r.user_id IN (SELECT id FROM users)",
            None,
        ),
        ("TRUNCATE seeded_reactions", None),
        ("COPY seeded_reactions FROM STDIN", Some(&comment_reactions)),
        (
            "INSERT INTO comment_reactions (comment_id, user_id, kind, created_at) \
             SELECT r.subject_id, r.user_id, r.kind, c.created_at + (now() - c.created_at) / 3 \
             FROM seeded_reactions r JOIN comments c ON c.id = r.subject_id \
             WHERE r.user_id IN (SELECT id FROM users)",
            None,
        ),
        ("DROP TABLE seeded_reactions", None),
        (
            "CREATE TEMP TABLE seeded_saves (user_id bigint, post_id bigint, seconds_ago bigint) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_saves FROM STDIN", Some(&saves)),
        // Oldest save first, so the newest save gets the highest id, as it would have.
        (
            "INSERT INTO saved_posts (user_id, post_id, created_at) \
             SELECT s.user_id, s.post_id, greatest(now() - make_interval(secs => s.seconds_ago), p.created_at) \
             FROM seeded_saves s JOIN posts p ON p.id = s.post_id \
             WHERE s.user_id IN (SELECT id FROM users) ORDER BY s.seconds_ago DESC, s.user_id, s.post_id",
            None,
        ),
        ("DROP TABLE seeded_saves", None),
    ] {
        match data {
            Some(rows) => {
                let mut copy = native.copy_in_raw(statement).await?;
                copy.send(rows.as_bytes()).await?;
                copy.finish().await?;
            }
            None => {
                db::sqlx::query(statement).execute(&mut *native).await?;
            }
        }
    }
    drop(native);

    // The counts the app keeps, worked out once by the statements `koma:recount` uses.
    for statement in [
        "INSERT INTO post_reaction_counts (post_id, kind, count) \
         SELECT post_id, kind, count(*) FROM post_reactions GROUP BY post_id, kind",
        "INSERT INTO comment_reaction_counts (comment_id, kind, count) \
         SELECT comment_id, kind, count(*) FROM comment_reactions GROUP BY comment_id, kind",
        hashtags::RECOUNT,
        "UPDATE hashtags h SET last_used_at = u.at FROM \
         (SELECT hashtag_id, max(created_at) AS at FROM post_hashtags GROUP BY hashtag_id) u \
         WHERE h.id = u.hashtag_id",
    ] {
        connection.query(statement).statement().await?;
    }

    Ok(Report {
        tags: names.len() as u64,
        tagged: per_post.len() as u64,
        reactions: (post_reactions.lines().count() + comment_reactions.lines().count()) as u64,
        saves: saves.lines().count() as u64,
    })
}

/// Up to `count` distinct fans, never `author`.
fn pick_reactors(rng: &mut Rng, into: &mut Vec<u64>, count: u64, users: u64, author: u64) {
    into.clear();
    let wanted = count.min(users.saturating_sub(1));
    let mut tries = 0;
    while (into.len() as u64) < wanted && tries < wanted * 4 {
        let user = 1 + rng.below(users);
        if user != author && !into.contains(&user) {
            into.push(user);
        }
        tries += 1;
    }
}
