//! Conversations under posts. Most posts get a handful of comments soon after they go up; a few
//! become long threads, so the post page has something heavy to benchmark. About a third of
//! comments start a thread of replies, and the post's author often answers in it.
//!
//! The rows are generated here, sorted by time and numbered, so ids rise with time as they do when
//! people really comment, and every reply's thread already has its id when it is written.

use std::cmp::Reverse;
use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::{Rng, STAFF};
use super::posts::unit;

pub struct Report {
    pub comments: u64,
    pub replies: u64,
    pub removed: u64,
}

const COMMENTS: &[&str] = &[
    "This is exactly how I felt watching it.",
    "Hard agree. The pacing this season has been perfect.",
    "Now I need to rewatch it.",
    "Okay but the soundtrack though.",
    "Respectfully, I think the manga handled this part better.",
    "Adding this to my list right now.",
    "The animators really went all out here.",
    "You put it into words better than I could.",
    "Same! I was not ready.",
    "Counterpoint: the slower episodes are the best ones.",
    "Which scene got you the most?",
    "Saving this post for when I've caught up.",
    "The voice acting in that moment gave me chills.",
    "I watched it twice in a row. No regrets.",
];

/// Only under posts about an episode, and always marked as spoilers.
const SPOILERS: &[&str] = &[
    "When the mentor turned around I actually gasped.",
    "That last scene changes how the whole first arc reads.",
    "I can't believe they wrote my favourite out like that.",
    "The reveal about the letter was in the opening song all along.",
];

const REPLIES: &[&str] = &[
    "Right?!",
    "This. Exactly this.",
    "Fair point, I hadn't thought of it that way.",
    "Ha, same.",
    "I disagree a little, but I see where you're coming from.",
    "Wait until you get to the next episode.",
    "The soundtrack is doing so much work, agreed.",
    "I'm stealing this take.",
    "Okay, you've convinced me to rewatch it.",
    "Thank you! I thought I was the only one.",
];

const REMOVAL_REASONS: [&str; 2] = ["Spam.", "Harassing another fan."];

/// Seeds an average of `per_post` comments under each live post, plus their threads, then has the
/// moderator take down about one in 250.
pub async fn seed(users: u64, per_post: f64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query("TRUNCATE comments RESTART IDENTITY")
        .statement()
        .await?;
    connection
        .query("UPDATE posts SET comments_count = 0 WHERE comments_count <> 0")
        .statement()
        .await?;

    #[derive(db::FromRow)]
    struct Target {
        id: i64,
        user_id: i64,
        age: i64,
        about_episode: bool,
    }
    // Nobody has answered a post from the last two minutes yet, so every comment comes after its post.
    let targets = db::query!(
        "SELECT id, user_id, extract(epoch FROM now() - created_at)::bigint AS age, \
                episode_number IS NOT NULL AS about_episode \
         FROM posts WHERE removed_at IS NULL AND created_at < now() - interval '2 minutes' ORDER BY id"
    )
    .select_as::<Target>()
    .await?;

    struct Seeded {
        post: i64,
        user: u64,
        thread: Option<usize>,
        body: &'static str,
        spoiler: bool,
        seconds_ago: i64,
    }

    let mut rng = Rng::new(seed ^ 0xC033_E275);
    let users = users.max(1);
    // Roughly one post in 500 turns into a long conversation, whatever the profile's size.
    let busy_every = 499;
    let mut all: Vec<Seeded> = Vec::new();
    for post in &targets {
        let count = match post.id % busy_every == 0 {
            true => 40 + rng.below(160),
            false => (per_post * 6.0 * unit(&mut rng).powi(5)).round() as u64,
        };

        for _ in 0..count {
            // Most comments come soon after the post; a few trickle in much later.
            let delay = (post.age as f64 * unit(&mut rng).powi(4)) as i64;
            let seconds_ago = (post.age - delay).max(60);
            let spoiler = post.about_episode && rng.chance(0.12);
            let thread = all.len();
            all.push(Seeded {
                post: post.id,
                user: 1 + rng.below(users),
                thread: None,
                body: match spoiler {
                    true => rng.pick(SPOILERS),
                    false => rng.pick(COMMENTS),
                },
                spoiler,
                seconds_ago,
            });

            if !rng.chance(0.35) {
                continue;
            }
            let replies = 1 + (unit(&mut rng).powi(2) * 8.0) as u64;
            let mut at = seconds_ago;
            for _ in 0..replies {
                at = (at - 20 - (at as f64 * 0.4 * unit(&mut rng).powi(3)) as i64).max(10);
                let user = match rng.chance(0.3) {
                    true => post.user_id as u64,
                    false => 1 + rng.below(users),
                };
                all.push(Seeded {
                    post: post.id,
                    user,
                    thread: Some(thread),
                    body: rng.pick(REPLIES),
                    spoiler: false,
                    seconds_ago: at,
                });
            }
        }
    }

    // Oldest first. The sort is stable, so a reply written in the same second as its thread's first
    // comment still comes after it.
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&index| Reverse(all[index].seconds_ago));
    let mut ids = vec![0usize; all.len()];
    for (position, &index) in order.iter().enumerate() {
        ids[index] = position + 1;
    }

    let mut native = connection.acquire().await?;
    db::sqlx::query(
        "CREATE TEMP TABLE seeded_comments (id bigint, post_id bigint, user_id bigint, parent_id bigint, \
         body text, spoiler bool, seconds_ago bigint) ON COMMIT PRESERVE ROWS",
    )
    .execute(&mut *native)
    .await?;
    let mut copy = native.copy_in_raw("COPY seeded_comments FROM STDIN").await?;
    let mut rows = String::with_capacity(8 << 20);
    for &index in &order {
        let comment = &all[index];
        let parent = comment
            .thread
            .map_or_else(|| "\\N".to_owned(), |thread| ids[thread].to_string());
        let _ = writeln!(
            rows,
            "{}\t{}\t{}\t{parent}\t{}\t{}\t{}",
            ids[index], comment.post, comment.user, comment.body, comment.spoiler, comment.seconds_ago
        );
        // Stream it in pieces rather than holding millions of rows as one string.
        if rows.len() > 8 << 20 {
            copy.send(rows.as_bytes()).await?;
            rows.clear();
        }
    }
    copy.send(rows.as_bytes()).await?;
    copy.finish().await?;

    for statement in [
        "INSERT INTO comments (id, post_id, user_id, parent_id, body, spoiler, created_at, updated_at) \
         SELECT id, post_id, user_id, parent_id, body, spoiler, \
                now() - make_interval(secs => seconds_ago), now() - make_interval(secs => seconds_ago) \
         FROM seeded_comments ORDER BY id",
        "DROP TABLE seeded_comments",
        "SELECT setval(pg_get_serial_sequence('comments', 'id'), greatest((SELECT max(id) FROM comments), 1))",
    ] {
        db::sqlx::query(db::sqlx::AssertSqlSafe(statement))
            .execute(&mut *native)
            .await?;
    }
    drop(native);

    // Removed comments for the Desk to show, never the staff's own.
    let moderator = STAFF
        .iter()
        .find(|(_, role)| *role == "moderator")
        .map_or(3, |(id, _)| *id) as i64;
    let staff = STAFF.len() as i64;
    let [spam, harassment] = REMOVAL_REASONS;
    let removed = db::query!(
        "UPDATE comments SET removed_at = created_at + interval '3 hours', removed_by = {moderator}, \
         removal_reason = CASE WHEN id % 2 = 0 THEN {spam} ELSE {harassment} END \
         WHERE id % 251 = 0 AND user_id > {staff}"
    )
    .update()
    .await?;

    // The counts the app keeps as people comment, worked out once here for everything at once.
    for statement in [
        "UPDATE comments t SET replies_count = r.n FROM ( \
             SELECT parent_id, count(*)::int AS n FROM comments \
             WHERE parent_id IS NOT NULL AND removed_at IS NULL GROUP BY parent_id) r \
         WHERE t.id = r.parent_id",
        "UPDATE posts p SET comments_count = c.n FROM ( \
             SELECT post_id, count(*)::int AS n FROM comments WHERE removed_at IS NULL GROUP BY post_id) c \
         WHERE p.id = c.post_id",
    ] {
        connection.query(statement).statement().await?;
    }

    let replies = all.iter().filter(|comment| comment.thread.is_some()).count() as u64;

    Ok(Report {
        comments: all.len() as u64 - replies,
        replies,
        removed,
    })
}
