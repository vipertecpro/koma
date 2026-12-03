//! Friends: people you follow who follow you back, and people you might want to follow.
//!
//! A friendship isn't stored anywhere. It's two rows in `follows` pointing at each other, so it
//! starts and ends with the follows themselves and can never disagree with them. Both lists of a
//! person's follows are already public, so their friends are too.
//!
//! Suggestions come from two places, in this order: people your friends follow ("followed by
//! three of your friends"), then people watching the same series as you ("also watching …").
//! Each is one bounded query, so a fan with ten thousand follows costs no more than one with ten.

use laravel::db;
use serde::Serialize;

use crate::actions::blocks::Visibility;
use crate::http::resources::PersonSummary;
use crate::models::User;

/// How many friends' follows feed the suggestions. Recent friends are the ones whose circles
/// matter now, and a cap keeps the query's cost flat.
const FRIENDS_SAMPLED: i64 = 200;
/// How many of your series, and how many of each one's watchers, the watchlist suggestions look at.
const SERIES_SAMPLED: i64 = 5;
const WATCHERS_SAMPLED: i64 = 60;

/// One page of a person's friends, the most recently made first. The cursor is the time and id
/// of the last row, as on the followers page, so every page costs the same.
pub async fn page(user_id: i64, before: Option<&str>, size: i64) -> laravel::Result<(Vec<User>, Option<String>)> {
    let (at, id) = parse_cursor(before);
    // A friendship is as old as the later of its two follows. Who the reader may see is the
    // handler's to apply, as on followers (track B).
    let rows = db::default_connection_for::<db::sqlx::Postgres>()?
        .query(
            "SELECT f.followee_id, extract(epoch FROM greatest(f.created_at, b.created_at))::float8 AS made \
             FROM follows f \
             JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id \
             JOIN users u ON u.id = f.followee_id AND u.banned_at IS NULL \
             WHERE f.follower_id = $1 \
               AND (greatest(f.created_at, b.created_at), f.followee_id) < (to_timestamp($2) AT TIME ZONE 'UTC', $3) \
             ORDER BY greatest(f.created_at, b.created_at) DESC, f.followee_id DESC LIMIT $4",
        )
        .bind(user_id)
        .bind(at)
        .bind(id)
        .bind(size + 1)
        .select()
        .await?;

    let mut keys = Vec::with_capacity(rows.len());
    for row in &rows {
        keys.push((
            db::sqlx::Row::try_get::<i64, _>(row, 0)?,
            db::sqlx::Row::try_get::<f64, _>(row, 1)?,
        ));
    }
    let next = (keys.len() as i64 > size).then(|| {
        let (id, at) = keys[size as usize - 1];
        format!("{at}:{id}")
    });
    keys.truncate(size as usize);

    let ids: Vec<i64> = keys.iter().map(|(id, _)| *id).collect();
    Ok((people(&ids).await?, next))
}

/// How many friends a person has.
pub async fn count(user_id: i64) -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT count(*) FROM follows f \
         JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id \
         JOIN users u ON u.id = f.followee_id AND u.banned_at IS NULL \
         WHERE f.follower_id = {user_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

/// Someone a fan might want to follow, and why they're suggested.
#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub person: PersonSummary,
    pub reason: Reason,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// Followed by this many of your friends.
    Friends { count: i64 },
    /// Watching this series, which you're watching too, and `count` of your series in all.
    Watching { series: String, slug: String, count: i64 },
}

/// Up to `limit` people to follow: never yourself, anyone you already follow, or a banned fan.
pub async fn suggestions(user_id: i64, limit: i64) -> laravel::Result<Vec<Suggestion>> {
    #[derive(db::FromRow)]
    struct ByFriends {
        id: i64,
        shared: i64,
    }
    let (friends_sampled, series_sampled, watchers_sampled) = (FRIENDS_SAMPLED, SERIES_SAMPLED, WATCHERS_SAMPLED);
    // Track B: never someone a block stands between, either way, or whom the fan muted. Left out
    // before the LIMIT, so a muted crowd can't use up the suggestions.
    let visibility = Visibility::of(Some(user_id)).await?;
    let hidden = visibility.in_lists();
    let by_friends = db::query!(
        "WITH friends AS ( \
             SELECT f.followee_id AS id FROM follows f \
             JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id \
             WHERE f.follower_id = {user_id} ORDER BY f.created_at DESC LIMIT {friends_sampled}) \
         SELECT x.followee_id AS id, count(*) AS shared FROM follows x \
         WHERE x.follower_id IN (SELECT id FROM friends) AND x.followee_id <> {user_id} \
           AND x.followee_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
           AND NOT EXISTS (SELECT 1 FROM follows m WHERE m.follower_id = {user_id} AND m.followee_id = x.followee_id) \
         GROUP BY x.followee_id ORDER BY shared DESC, x.followee_id LIMIT {limit}"
    )
    .select_as::<ByFriends>()
    .await?;

    #[derive(db::FromRow)]
    struct ByWatching {
        id: i64,
        shared: i64,
        series_id: i64,
    }
    // A popular series has a hundred thousand watchers; sampling a few dozen of each keeps this
    // as cheap for a fan of hits as for a fan of rarities.
    let by_watching = db::query!(
        "WITH mine AS ( \
             SELECT series_id FROM watchlist_entries \
             WHERE user_id = {user_id} AND status IN ('watching', 'completed') \
             ORDER BY updated_at DESC LIMIT {series_sampled}) \
         SELECT w.user_id AS id, count(*) AS shared, min(m.series_id) AS series_id \
         FROM mine m CROSS JOIN LATERAL ( \
             SELECT user_id FROM watchlist_entries e \
             WHERE e.series_id = m.series_id AND e.status IN ('watching', 'completed') AND e.user_id <> {user_id} \
             LIMIT {watchers_sampled}) w \
         WHERE NOT EXISTS (SELECT 1 FROM follows f WHERE f.follower_id = {user_id} AND f.followee_id = w.user_id) \
           AND w.user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
         GROUP BY w.user_id ORDER BY shared DESC, w.user_id LIMIT {limit}"
    )
    .select_as::<ByWatching>()
    .await?;

    let mut picked: Vec<(i64, Reason)> = by_friends
        .iter()
        .map(|row| (row.id, Reason::Friends { count: row.shared }))
        .collect();
    let series_ids: Vec<i64> = by_watching.iter().map(|row| row.series_id).collect();
    let titles = crate::models::Series::query()
        .filter(crate::models::Series::id.is_in(series_ids))
        .get()
        .await?;
    for row in &by_watching {
        if picked.iter().any(|(id, _)| *id == row.id) {
            continue;
        }
        if let Some(series) = titles.iter().find(|series| series.id == row.series_id) {
            picked.push((
                row.id,
                Reason::Watching {
                    series: series.title.clone(),
                    slug: series.slug.clone(),
                    count: row.shared,
                },
            ));
        }
    }

    let ids: Vec<i64> = picked.iter().map(|(id, _)| *id).collect();
    let found = people(&ids).await?;
    Ok(picked
        .into_iter()
        .filter_map(|(id, reason)| {
            let person = found.iter().find(|person| person.id == id)?;
            Some(Suggestion {
                person: PersonSummary::from(person),
                reason,
            })
        })
        .take(limit as usize)
        .collect())
}

/// The fans with these ids, in the order given, leaving out anyone banned.
async fn people(ids: &[i64]) -> laravel::Result<Vec<User>> {
    let mut people = User::query().filter(User::id.is_in(ids.to_vec())).get().await?;
    people.retain(|person| person.banned_at.is_none());
    people.sort_by_key(|person| ids.iter().position(|id| *id == person.id));
    Ok(people)
}

/// A moment after every row, as Unix seconds, for the first page.
const FAR_FUTURE: f64 = 1e11;

fn parse_cursor(cursor: Option<&str>) -> (f64, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((at.parse().ok()?, id.parse().ok()?)))
        .unwrap_or((FAR_FUTURE, i64::MAX))
}
