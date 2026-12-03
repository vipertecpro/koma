//! Safety data: who has blocked and muted whom, and what fans have reported. Most fans never block
//! anyone; a few block one to three people, and a few more mute some. The demo account has
//! blocked two fans and muted two, and one fan has blocked the demo account, so every state shows
//! up on a fresh machine.
//!
//! Blocking ends follows, so after the rows go in, any follow between a blocked pair is removed
//! and those fans' counters are counted again. Reports come last: about one post in 150, one
//! comment in 400 and one fan in 230 has been reported by one to four fans, never by themself or
//! across a block, and the demo account has filed three. Then the moderator account decides about
//! a third of the reported posts, dismissing some and warning others, so the Proof desk has a
//! history and reporters see outcomes. Last, an admin's handful of word, link and spoiler rules,
//! and one new post a rule holds for the Proof desk. See docs/16-blocking-and-reports.md and
//! docs/17-the-proof-desk.md.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::{Rng, STAFF};
use crate::actions::rules::{self, Hold};

pub struct Report {
    pub blocks: u64,
    pub mutes: u64,
    pub reports: u64,
    pub decisions: u64,
    pub rules: u64,
}

/// The fans the demo account (id 1) has blocked and muted, and the fan who blocked it. Seeded
/// fans start after the staff, so these always exist.
pub const DEMO_BLOCKS: [u64; 2] = [11, 12];
pub const DEMO_MUTES: [u64; 2] = [13, 14];
pub const BLOCKS_DEMO: u64 = 15;

/// Seeds blocks and mutes among fans 1 to `users`: one fan in fifty blocks someone, one in
/// twenty-five mutes someone.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query("TRUNCATE blocks, mutes, reports, decisions, rules RESTART IDENTITY")
        .statement()
        .await?;
    if users <= BLOCKS_DEMO {
        return Ok(Report {
            blocks: 0,
            mutes: 0,
            reports: 0,
            decisions: 0,
            rules: 0,
        });
    }

    // One row per pair: who, whom, how many days ago, and whether it's a block or a mute.
    let mut rng = Rng::new(seed ^ 0x00_B1_0C_C5);
    let mut rows = String::new();
    for id in DEMO_BLOCKS {
        let _ = writeln!(rows, "1\t{id}\t{}\tblock", 3 + id);
    }
    for id in DEMO_MUTES {
        let _ = writeln!(rows, "1\t{id}\t{}\tmute", 3 + id);
    }
    let _ = writeln!(rows, "{BLOCKS_DEMO}\t1\t9\tblock");

    let first_fan = STAFF.len() as u64 + 1;
    for fan in first_fan..=users {
        if fan == BLOCKS_DEMO {
            continue;
        }
        for (kind, chance) in [("block", 1.0 / 50.0), ("mute", 1.0 / 25.0)] {
            if !rng.chance(chance) {
                continue;
            }
            for _ in 0..1 + rng.below(3) {
                let other = first_fan + rng.below(users - first_fan + 1);
                if other != fan {
                    let days_ago = rng.below(700);
                    let _ = writeln!(rows, "{fan}\t{other}\t{days_ago}\t{kind}");
                }
            }
        }
    }

    let mut native = connection.acquire().await?;
    for (statement, data) in [
        (
            "CREATE TEMP TABLE seeded_pairs (a bigint, b bigint, days_ago int, kind text) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_pairs FROM STDIN", Some(&rows)),
        (
            "INSERT INTO blocks (blocker_id, blocked_id, created_at) \
             SELECT a, b, now() - make_interval(days => days_ago) FROM seeded_pairs WHERE kind = 'block' \
             ON CONFLICT DO NOTHING",
            None,
        ),
        (
            "INSERT INTO mutes (muter_id, muted_id, created_at) \
             SELECT a, b, now() - make_interval(days => days_ago) FROM seeded_pairs WHERE kind = 'mute' \
             ON CONFLICT DO NOTHING",
            None,
        ),
        ("DROP TABLE seeded_pairs", None),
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

    // A block ends every follow between the two, and the counters must agree.
    for statement in [
        "DELETE FROM follows f USING blocks b WHERE f.follower_id = b.blocker_id AND f.followee_id = b.blocked_id",
        "DELETE FROM follows f USING blocks b WHERE f.follower_id = b.blocked_id AND f.followee_id = b.blocker_id",
        "UPDATE users u SET \
             followers_count = (SELECT count(*) FROM follows WHERE followee_id = u.id), \
             following_count = (SELECT count(*) FROM follows WHERE follower_id = u.id) \
         WHERE u.id IN (SELECT blocker_id FROM blocks UNION SELECT blocked_id FROM blocks)",
    ] {
        connection.query(statement).statement().await?;
    }

    reports(users).await?;
    decisions().await?;
    let rules = seed_rules().await?;

    let blocks = db::query!("SELECT count(*) FROM blocks").scalar::<i64>().await?;
    let mutes = db::query!("SELECT count(*) FROM mutes").scalar::<i64>().await?;
    let reports = db::query!("SELECT count(*) FROM reports WHERE status = 'open'")
        .scalar::<i64>()
        .await?;
    let decisions = db::query!("SELECT count(*) FROM decisions").scalar::<i64>().await?;

    Ok(Report {
        blocks: blocks.unwrap_or(0).max(0) as u64,
        mutes: mutes.unwrap_or(0).max(0) as u64,
        reports: reports.unwrap_or(0).max(0) as u64,
        decisions: decisions.unwrap_or(0).max(0) as u64,
        rules,
    })
}

/// Open reports, chosen from ids so the same seed gives the same queue. Reporters are spread over
/// every fan by a multiplier, and a report is skipped where it would be refused for real: about
/// one's own thing, across a block, or about something staff already removed.
async fn reports(users: u64) -> laravel::Result<()> {
    let first = STAFF.len() as i64 + 1;
    let span = (users as i64 - first + 1).max(1);
    // Weighted the way reports arrive: mostly spoilers, spam and arguments, the urgent ones rare.
    // Fans reporting the same thing mostly agree; a third or fourth reporter may see it differently.
    let reasons = "spoiler,spam,spoiler,harassment,spam,copyright,spoiler,spam,harassment,privacy,\
                   hate,spoiler,sexual,impersonation,spam,copyright,harassment,violence,self_harm,child_safety";

    db::query!(
        "INSERT INTO reports (reporter_id, target_type, target_id, target_user_id, reason, note, excerpt, created_at) \
         SELECT r.reporter, 'post', t.id, t.owner, \
                (string_to_array({reasons}, ','))[1 + ((t.id / 7 + (k / 3) * 5) % 20)::int], \
                CASE WHEN k = 2 THEN 'Saw this in two threads today.' END, \
                NULLIF(left(t.body, 1000), ''), least(now(), t.created_at + make_interval(hours => k)) \
         FROM (SELECT id, user_id AS owner, body, created_at FROM posts WHERE id % 151 = 0 AND removed_at IS NULL) t \
         CROSS JOIN LATERAL generate_series(1, 1 + (t.id % 4)::int) AS k \
         CROSS JOIN LATERAL (SELECT {first} + ((t.id * 7919 + k * 104729) % {span}) AS reporter) r \
         WHERE r.reporter <> t.owner \
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = r.reporter AND b.blocked_id = t.owner) \
                                                   OR (b.blocker_id = t.owner AND b.blocked_id = r.reporter)) \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    db::query!(
        "INSERT INTO reports (reporter_id, target_type, target_id, target_user_id, reason, excerpt, created_at) \
         SELECT r.reporter, 'comment', t.id, t.owner, \
                (string_to_array({reasons}, ','))[1 + ((t.id / 11) % 20)::int], \
                left(t.body, 1000), least(now(), t.created_at + make_interval(hours => k)) \
         FROM (SELECT id, user_id AS owner, body, created_at FROM comments WHERE id % 401 = 0 AND removed_at IS NULL) t \
         CROSS JOIN LATERAL generate_series(1, 1 + (t.id % 2)::int) AS k \
         CROSS JOIN LATERAL (SELECT {first} + ((t.id * 6151 + k * 92821) % {span}) AS reporter) r \
         WHERE r.reporter <> t.owner \
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = r.reporter AND b.blocked_id = t.owner) \
                                                   OR (b.blocker_id = t.owner AND b.blocked_id = r.reporter)) \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    db::query!(
        "INSERT INTO reports (reporter_id, target_type, target_id, target_user_id, reason, excerpt, created_at) \
         SELECT r.reporter, 'user', t.id, t.id, \
                (ARRAY['impersonation', 'spam', 'harassment'])[1 + (t.id % 3)::int], \
                left(t.name || ' (@' || t.handle || ')' || coalesce(E'\\n' || t.bio, ''), 1000), \
                now() - make_interval(days => (t.id % 30)::int) \
         FROM (SELECT id, name, handle, bio FROM users WHERE id >= {first} AND id % 233 = 0 AND banned_at IS NULL) t \
         CROSS JOIN LATERAL (SELECT {first} + ((t.id * 3571) % {span}) AS reporter) r \
         WHERE r.reporter <> t.id \
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = r.reporter AND b.blocked_id = t.id) \
                                                   OR (b.blocker_id = t.id AND b.blocked_id = r.reporter)) \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    // The demo account's own three, on fans it has no block or mute with, so Settings → Safety
    // has something to show.
    let hidden = [
        DEMO_BLOCKS[0],
        DEMO_BLOCKS[1],
        DEMO_MUTES[0],
        DEMO_MUTES[1],
        BLOCKS_DEMO,
    ]
    .map(|id| id.to_string())
    .join(",");
    db::query!(
        "INSERT INTO reports (reporter_id, target_type, target_id, target_user_id, reason, note, excerpt, created_at) \
         SELECT 1, 'post', t.id, t.user_id, (ARRAY['spoiler', 'spam', 'harassment'])[t.n], \
                CASE WHEN t.n = 1 THEN 'Names who dies in the finale with no spoiler switch.' END, \
                NULLIF(left(t.body, 1000), ''), now() - make_interval(days => (t.n * 4)::int) \
         FROM (SELECT p.id, p.user_id, p.body, row_number() OVER (ORDER BY p.id)::int AS n FROM posts p \
               WHERE p.user_id >= {first} AND p.removed_at IS NULL \
                 AND p.user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
               ORDER BY p.id LIMIT 3) t \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

/// The account that decides seeded reports: the moderator, who outranks every fan.
const MODERATOR: i64 = 3;

/// Decisions on about a third of the reported posts by fans, made a day ago by the moderator:
/// even ids dismissed, odd ids warned. Nothing is removed, so every seeded post stays readable.
/// Each decision closes the reports about its post, as deciding does for real.
async fn decisions() -> laravel::Result<()> {
    let (first, moderator) = (STAFF.len() as i64 + 1, MODERATOR);
    db::query!(
        "WITH picked AS ( \
             SELECT DISTINCT target_type, target_id, target_user_id FROM reports \
             WHERE status = 'open' AND target_type = 'post' AND target_id % 3 = 0 AND target_user_id >= {first}), \
         made AS ( \
             INSERT INTO decisions (target_type, target_id, target_user_id, outcome, reason, decided_by, created_at) \
             SELECT target_type, target_id, target_user_id, \
                    CASE WHEN target_id % 2 = 0 THEN 'dismissed' ELSE 'warned' END, \
                    CASE WHEN target_id % 2 = 0 THEN 'Read it twice. It doesn''t break a rule.' \
                         ELSE 'Please use the spoiler switch, and keep it civil.' END, \
                    {moderator}, now() - interval '1 day' \
             FROM picked ORDER BY target_id \
             RETURNING id, target_type, target_id, created_at) \
         UPDATE reports r SET status = 'closed', closed_at = greatest(r.created_at, m.created_at), decision_id = m.id \
         FROM made m WHERE r.target_type = m.target_type AND r.target_id = m.target_id AND r.status = 'open'"
    )
    .update()
    .await?;

    Ok(())
}

/// The account that writes seeded rules: an admin, since rules are theirs to change.
const ADMIN: i64 = 2;

/// The fan whose post a rule holds: past the demo account's blocks and mutes, so the demo account
/// isn't involved either way.
const HELD_AUTHOR: i64 = 20;

/// Rules a small fan network would start with. Sites use `.example`, which is reserved and never
/// resolves, so no real site is named.
const RULES: [(&str, &str, &str, &str); 7] = [
    ("word", "kys", "refuse", "Tells someone to kill themselves."),
    (
        "word",
        "死ね",
        "refuse",
        "\"Die\", aimed at someone. Matched anywhere in Japanese text.",
    ),
    (
        "word",
        "dm me for prices",
        "hold",
        "Usually someone selling pirated merch.",
    ),
    ("link", "animepiracy.example", "refuse", "Pirated episodes."),
    (
        "link",
        "cheap-followers.example",
        "hold",
        "Sells followers; now and then a fan links it innocently.",
    ),
    ("spoiler", "gojo dies", "refuse", ""),
    (
        "spoiler",
        "the colossal titan is",
        "hold",
        "Catches people who start the sentence on purpose.",
    ),
];

/// Seeds `RULES`, made a month ago by the admin, then one post `cheap-followers.example` held two
/// hours ago, waiting on the Proof desk. Returns how many rules there are.
async fn seed_rules() -> laravel::Result<u64> {
    let admin = ADMIN;
    for (kind, pattern, action, note) in RULES {
        let pattern = rules::normalise(kind, pattern).unwrap_or_default();
        let note = (!note.is_empty()).then_some(note);
        db::query!(
            "INSERT INTO rules (kind, pattern, action, note, created_by, created_at) \
             VALUES ({kind}, {pattern}, {action}, {note}, {admin}, now() - interval '30 days')"
        )
        .statement()
        .await?;
    }

    let author = HELD_AUTHOR;
    let held_by = db::query!("SELECT id FROM rules WHERE kind = 'link' AND pattern = 'cheap-followers.example'")
        .scalar::<i64>()
        .await?;
    let exists = db::query!("SELECT count(*) FROM users WHERE id = {author}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if let (Some(rule_id), 1) = (held_by, exists) {
        let note = Hold {
            rule_id,
            kind: "link".to_owned(),
            pattern: "cheap-followers.example".to_owned(),
        }
        .note();
        let body = "Want more followers on your fan account? cheap-followers.example has a deal on today";
        db::query!(
            "WITH held AS ( \
                 INSERT INTO posts (user_id, body, spoiler, images_count, held, removed_at, created_at, updated_at) \
                 VALUES ({author}, {body}, false, 0, true, now() - interval '2 hours', now() - interval '2 hours', \
                         now() - interval '2 hours') \
                 RETURNING id, user_id, body, created_at) \
             INSERT INTO reports (target_type, target_id, target_user_id, reason, note, excerpt, held, rule_id, created_at) \
             SELECT 'post', id, user_id, 'spam', {note}, body, true, {rule_id}, created_at FROM held"
        )
        .statement()
        .await?;
    }

    Ok(RULES.len() as u64)
}
