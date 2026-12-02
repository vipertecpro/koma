//! When the next episode of a series a fan follows should air. Koma's catalogue dates the episodes
//! that have aired, weekly from the season a series started in, so the next one is projected on
//! the same weekly beat: always "expected", never promised.

use laravel::db;
use laravel::time::Timestamp;

use crate::models::User;

const WEEK: i64 = 7 * 24 * 60 * 60;
/// An episode due in the last 12 hours still counts as today's.
const GRACE: i64 = 12 * 60 * 60;

#[derive(Clone, Debug, db::FromRow)]
pub struct Upcoming {
    pub slug: String,
    pub title: String,
    pub title_native: Option<String>,
    pub theme_colour: Option<String>,
    pub cover_url: Option<String>,
    pub episodes_count: i32,
    pub number: i32,
    pub aired_at: Timestamp,
}

/// The next episode of each airing series the fan is watching or plans to watch, soonest first,
/// with when it's expected (Unix seconds).
pub async fn upcoming(user: &User, now: Timestamp) -> laravel::Result<Vec<(Upcoming, i32, i64)>> {
    let user_id = user.id;
    let latest = db::query!(
        "SELECT s.slug, s.title, s.title_native, s.theme_colour, s.cover_url, s.episodes_count, \
                latest.number, latest.aired_at \
         FROM watchlist_entries w \
         JOIN series s ON s.id = w.series_id \
         JOIN LATERAL ( \
             SELECT e.number, e.aired_at FROM episodes e \
             WHERE e.series_id = s.id AND e.aired_at IS NOT NULL ORDER BY e.number DESC LIMIT 1 \
         ) latest ON true \
         WHERE w.user_id = {user_id} AND w.status IN ('watching', 'planned') AND s.status = 'airing'"
    )
    .select_as::<Upcoming>()
    .await?;

    let mut next: Vec<_> = latest
        .into_iter()
        .filter_map(|row| {
            let (number, at) = next_episode(
                row.number,
                row.aired_at.as_second(),
                row.episodes_count,
                now.as_second(),
            )?;
            Some((row, number, at))
        })
        .collect();
    next.sort_by_key(|(_, _, at)| *at);
    Ok(next)
}

/// The number and expected time of the next episode after `number`, which aired at `aired`, on a
/// weekly beat. None once the series has run its `episodes` (0 when the count isn't known).
pub fn next_episode(number: i32, aired: i64, episodes: i32, now: i64) -> Option<(i32, i64)> {
    let weeks = ((now - GRACE - aired) as f64 / WEEK as f64).ceil().max(1.0) as i64;
    let next = number + i32::try_from(weeks).ok()?;
    if episodes > 0 && next > episodes {
        return None;
    }
    Some((next, aired + weeks * WEEK))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60;

    #[test]
    fn the_next_episode_follows_a_week_after_the_last() {
        assert_eq!(next_episode(8, 0, 12, 2 * DAY), Some((9, WEEK)));
        // Just aired a few hours ago: still today's episode.
        assert_eq!(next_episode(8, 0, 12, WEEK + 3 * 60 * 60), Some((9, WEEK)));
        // The catalogue is three weeks behind: the beat carries on.
        assert_eq!(next_episode(8, 0, 12, 20 * DAY), Some((11, 3 * WEEK)));
        // A finished run, and an unknown length.
        assert_eq!(next_episode(12, 0, 12, 2 * DAY), None);
        assert_eq!(next_episode(30, 0, 0, 2 * DAY), Some((31, WEEK)));
    }
}
