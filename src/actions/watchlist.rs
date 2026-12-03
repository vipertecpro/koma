//! A fan's watchlist. Each entry records a status and how many episodes they've seen; the
//! series' watcher count changes in the same transaction, so it's always exact.

use laravel::db;
use serde::{Deserialize, Serialize};

use crate::actions::spoilers::Progress;
use crate::models::{Series, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Watching,
    Completed,
    Planned,
    Paused,
    Dropped,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Watching => "watching",
            Status::Completed => "completed",
            Status::Planned => "planned",
            Status::Paused => "paused",
            Status::Dropped => "dropped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "watching" => Status::Watching,
            "completed" => Status::Completed,
            "planned" => Status::Planned,
            "paused" => Status::Paused,
            "dropped" => Status::Dropped,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct Entry {
    pub series_id: i64,
    pub status: String,
    pub progress: i32,
    pub score: Option<i16>,
}

impl Entry {
    pub fn progress(&self) -> Progress {
        Progress {
            watched: self.progress,
            completed: self.status == "completed",
        }
    }
}

pub async fn entry(user_id: i64, series_id: i64) -> laravel::Result<Option<Entry>> {
    db::query!(
        "SELECT series_id, status, progress, score FROM watchlist_entries \
         WHERE user_id = {user_id} AND series_id = {series_id}"
    )
    .select_one_as::<Entry>()
    .await
}

/// Adds or changes the fan's entry. Progress is clamped to the episodes that exist, and
/// reaching the last episode of a finished series marks it completed.
pub async fn save(
    user: &User,
    series: &Series,
    status: Status,
    progress: i32,
    score: Option<i16>,
) -> laravel::Result<Entry> {
    let progress = progress.clamp(0, series.episodes_count.max(0));
    let status = if progress == series.episodes_count && series.episodes_count > 0 && series.status == "finished" {
        Status::Completed
    } else {
        status
    };
    let progress = if status == Status::Completed {
        series.episodes_count
    } else {
        progress
    };
    let (user_id, series_id, status_name) = (user.id, series.id, status.as_str());

    db::transaction(async |_| {
        let inserted = db::query!(
            "INSERT INTO watchlist_entries (user_id, series_id, status, progress, score, created_at, updated_at) \
             VALUES ({user_id}, {series_id}, {status_name}, {progress}, {score}, now(), now()) \
             ON CONFLICT (user_id, series_id) DO UPDATE \
             SET status = EXCLUDED.status, progress = EXCLUDED.progress, score = EXCLUDED.score, updated_at = now() \
             RETURNING (xmax = 0) AS inserted"
        )
        .scalar::<bool>()
        .await?
        .unwrap_or(false);

        if inserted {
            db::query!("UPDATE series SET watchers_count = watchers_count + 1 WHERE id = {series_id}")
                .update()
                .await?;
        }

        Ok(())
    })
    .await?;

    Ok(Entry {
        series_id,
        status: status_name.to_owned(),
        progress,
        score,
    })
}

/// Records that the fan has seen up to `episode`, never moving their progress backwards.
pub async fn mark_watched(user: &User, series: &Series, episode: i32) -> laravel::Result<Entry> {
    let current = entry(user.id, series.id).await?;
    let progress = current.as_ref().map_or(0, |entry| entry.progress).max(episode);
    let score = current.as_ref().and_then(|entry| entry.score);

    save(user, series, Status::Watching, progress, score).await
}

pub async fn remove(user: &User, series: &Series) -> laravel::Result<()> {
    let (user_id, series_id) = (user.id, series.id);

    db::transaction(async |_| {
        let deleted = db::query!("DELETE FROM watchlist_entries WHERE user_id = {user_id} AND series_id = {series_id}")
            .delete()
            .await?;

        if deleted == 1 {
            db::query!("UPDATE series SET watchers_count = watchers_count - 1 WHERE id = {series_id}")
                .update()
                .await?;
        }

        Ok(())
    })
    .await
}

/// One line of a fan's public watchlist, as `/@handle/watchlist` and the API show it: the series
/// card, the status, how far they are and their score. Nothing in it can spoil an episode.
#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub series: crate::http::resources::SeriesCard,
    pub status: String,
    pub progress: i32,
    pub score: Option<i16>,
}

/// A page of `user_id`'s watchlist, most recently changed first, and the cursor for the next page.
/// The cursor is the last line's change time in microseconds and its series id, so a page costs
/// the same however deep it is (the `(user_id, updated_at)` index).
pub async fn lines(user_id: i64, before: Option<&str>, size: i64) -> laravel::Result<(Vec<Line>, Option<String>)> {
    let (micros, id) = parse_cursor(before);
    let (secs, rem) = (micros.div_euclid(1_000_000), micros.rem_euclid(1_000_000));
    let limit = size + 1;
    let rows = db::query!(
        "SELECT series_id, status, progress, score, (extract(epoch FROM updated_at) * 1000000)::bigint \
         FROM watchlist_entries \
         WHERE user_id = {user_id} AND (updated_at, series_id) < \
               ((to_timestamp({secs}::float8) AT TIME ZONE 'UTC') + {rem}::float8 * interval '1 microsecond', {id}) \
         ORDER BY updated_at DESC, series_id DESC LIMIT {limit}"
    )
    .select()
    .await?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        entries.push((
            row.try_get::<i64>(0)?,
            row.try_get::<String>(1)?,
            row.try_get::<i32>(2)?,
            row.try_get::<Option<i16>>(3)?,
            row.try_get::<i64>(4)?,
        ));
    }

    let next = (entries.len() as i64 > size).then(|| {
        let (id, _, _, _, at) = &entries[size as usize - 1];
        format!("{at}:{id}")
    });
    entries.truncate(size as usize);

    let ids: Vec<i64> = entries.iter().map(|entry| entry.0).collect();
    let series = Series::query().filter(Series::id.is_in(ids)).get().await?;
    let lines = entries
        .into_iter()
        .filter_map(|(id, status, progress, score, _)| {
            let series = series.iter().find(|series| series.id == id)?;
            Some(Line {
                series: crate::http::resources::SeriesCard::from(series),
                status,
                progress,
                score,
            })
        })
        .collect();

    Ok((lines, next))
}

/// A cursor that doesn't parse starts from the top, as no cursor does.
fn parse_cursor(before: Option<&str>) -> (i64, i64) {
    const TOP: (i64, i64) = (253_402_300_799_000_000, i64::MAX);

    before
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((at.parse().ok()?, id.parse().ok()?)))
        .filter(|(at, _): &(i64, i64)| (0..=TOP.0).contains(at))
        .unwrap_or(TOP)
}
