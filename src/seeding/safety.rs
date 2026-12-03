//! Safety data: who has blocked and muted whom. Most fans never block anyone; a few block one to
//! three people, and a few more mute some. The demo account has blocked two fans and muted two,
//! and one fan has blocked the demo account, so every state shows up on a fresh machine.
//!
//! Blocking ends follows, so after the rows go in, any follow between a blocked pair is removed
//! and those fans' counters are counted again. See docs/16-blocking-and-reports.md.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::{Rng, STAFF};

pub struct Report {
    pub blocks: u64,
    pub mutes: u64,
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
    connection.query("TRUNCATE blocks, mutes").statement().await?;
    if users <= BLOCKS_DEMO {
        return Ok(Report { blocks: 0, mutes: 0 });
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

    let blocks = db::query!("SELECT count(*) FROM blocks").scalar::<i64>().await?;
    let mutes = db::query!("SELECT count(*) FROM mutes").scalar::<i64>().await?;

    Ok(Report {
        blocks: blocks.unwrap_or(0).max(0) as u64,
        mutes: mutes.unwrap_or(0).max(0) as u64,
    })
}
