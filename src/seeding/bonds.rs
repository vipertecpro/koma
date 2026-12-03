//! What ties fans to characters and places: their 推し, birthday wishes on today's birthdays, and
//! stamps from the real places stories are set in. Fame is skewed the way it is in real
//! fandoms: a few characters are many fans' oshi, and most have a handful.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::Rng;
use crate::actions::birthdays;

pub struct Report {
    pub oshi: u64,
    pub wishes: u64,
    pub stamps: u64,
}

/// Seeds the bonds for fans 1 to `users`. About two fans in five have an oshi, and one in thirty
/// has been on a pilgrimage.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    let characters = db::query!("SELECT count(*) FROM characters")
        .scalar::<i64>()
        .await?
        .unwrap_or(0) as u64;
    let places = db::query!("SELECT count(*) FROM places")
        .scalar::<i64>()
        .await?
        .unwrap_or(0) as u64;
    let mut rng = Rng::new(seed ^ 0x05_41_00_5A);

    let mut oshi = String::new();
    let mut stamps = String::new();
    let mut chosen: Vec<u64> = Vec::new();
    for user in 1..=users {
        if characters > 0 && rng.chance(0.4) {
            let character = skewed(&mut rng, characters, 3.0);
            let days_ago = rng.below(900);
            let _ = writeln!(oshi, "{user}\t{character}\t{days_ago}");
        }
        if places > 0 && rng.chance(1.0 / 30.0) {
            chosen.clear();
            for _ in 0..1 + rng.below(5) {
                let place = skewed(&mut rng, places, 2.0);
                if !chosen.contains(&place) {
                    chosen.push(place);
                    let days_ago = rng.below(700);
                    let _ = writeln!(stamps, "{user}\t{place}\t{days_ago}");
                }
            }
        }
    }

    let mut native = connection.acquire().await?;
    for (statement, data) in [
        (
            "CREATE TEMP TABLE seeded_oshi (user_id bigint, character_id bigint, days_ago int) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_oshi FROM STDIN", Some(&oshi)),
        (
            "UPDATE users SET oshi_id = s.character_id, oshi_since = now() - make_interval(days => s.days_ago) \
             FROM seeded_oshi s WHERE users.id = s.user_id",
            None,
        ),
        ("DROP TABLE seeded_oshi", None),
        (
            "CREATE TEMP TABLE seeded_stamps (user_id bigint, place_id bigint, days_ago int) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_stamps FROM STDIN", Some(&stamps)),
        (
            "INSERT INTO place_stamps (user_id, place_id, stamped_on) \
             SELECT user_id, place_id, current_date - days_ago FROM seeded_stamps \
             WHERE user_id IN (SELECT id FROM users) ON CONFLICT DO NOTHING",
            None,
        ),
        ("DROP TABLE seeded_stamps", None),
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

    demo_oshi().await?;
    let wishes = birthday_wishes().await?;

    for statement in [
        "UPDATE characters SET oshi_count = counts.n FROM \
         (SELECT oshi_id, count(*) AS n FROM users WHERE oshi_id IS NOT NULL GROUP BY oshi_id) AS counts \
         WHERE characters.id = counts.oshi_id",
        "UPDATE places SET stamps_count = counts.n FROM \
         (SELECT place_id, count(*) AS n FROM place_stamps GROUP BY place_id) AS counts \
         WHERE places.id = counts.place_id",
    ] {
        connection.query(statement).statement().await?;
    }

    Ok(Report {
        oshi: oshi.lines().count() as u64,
        wishes,
        stamps: stamps.lines().count() as u64,
    })
}

/// A number from 1 to `count`, low numbers far likelier: the catalogue's ids follow its ranking,
/// so the best-known characters and places come first.
fn skewed(rng: &mut Rng, count: u64, power: f64) -> u64 {
    let unit = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
    ((count as f64 * unit.powf(power)) as u64).min(count - 1) + 1
}

/// The demo fan's oshi is the lead of a series they finished, one with a picture if there is
/// one, so the screens people see first show a face.
async fn demo_oshi() -> laravel::Result<()> {
    db::default_connection_for::<Postgres>()?
        .query(
            "UPDATE users SET oshi_since = now() - interval '200 days', oshi_id = ( \
                 SELECT cs.character_id FROM watchlist_entries w \
                 JOIN character_series cs ON cs.series_id = w.series_id AND cs.position = 0 \
                 JOIN characters c ON c.id = cs.character_id \
                 WHERE w.user_id = users.id \
                 ORDER BY c.image_url IS NOT NULL DESC, w.status = 'completed' DESC, w.updated_at DESC LIMIT 1) \
             WHERE id = 1",
        )
        .statement()
        .await?;

    Ok(())
}

/// Wishes for the characters whose birthday is today in Japan: from every fan whose oshi they
/// are, and from one fan in fifty besides.
async fn birthday_wishes() -> laravel::Result<u64> {
    let today = birthdays::today()?;
    let ids: Vec<i64> = birthdays::born_today(today, 1000)
        .await?
        .iter()
        .map(|character| character.id)
        .collect();
    let year = today.year();
    if ids.is_empty() {
        return Ok(0);
    }

    let written = db::query!(
        "INSERT INTO birthday_wishes (character_id, year, user_id, created_at) \
         SELECT c.id, {year}, u.id, now() - make_interval(mins => (u.id % 600)::int) \
         FROM characters c JOIN users u ON u.oshi_id = c.id OR (u.id * 7919 + c.id) % 50 = 0 \
         WHERE c.id IN ({...ids}) ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?
    .rows_affected();
    db::query!(
        "INSERT INTO birthday_wish_counts (character_id, year, wishes) \
         SELECT character_id, year, count(*) FROM birthday_wishes WHERE year = {year} AND character_id IN ({...ids}) \
         GROUP BY character_id, year \
         ON CONFLICT (character_id, year) DO UPDATE SET wishes = excluded.wishes"
    )
    .insert()
    .await?;

    Ok(written)
}
