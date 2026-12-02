//! The rails on the home and landing pages. Each one is a single indexed query for ids, then one
//! fetch of those rows, so every rail costs two short queries however large the catalogue gets.

use laravel::db;

use crate::models::Series;

/// The first column of every row, as ids.
macro_rules! ids {
    ($query:expr) => {
        $query
            .select()
            .await?
            .iter()
            .map(|row| row.try_get::<i64>(0))
            .collect::<laravel::Result<Vec<i64>>>()?
    };
}

pub async fn popular(limit: i64) -> laravel::Result<Vec<Series>> {
    let ids = ids!(db::query!(
        "SELECT id FROM series ORDER BY watchers_count DESC, id LIMIT {limit}"
    ));
    by_ids(ids).await
}

pub async fn airing(limit: i64) -> laravel::Result<Vec<Series>> {
    let ids = ids!(db::query!(
        "SELECT id FROM series WHERE status = 'airing' ORDER BY watchers_count DESC, id LIMIT {limit}"
    ));
    by_ids(ids).await
}

/// The highest cross-site scores among series enough people have watched to judge.
pub async fn top_rated(limit: i64) -> laravel::Result<Vec<Series>> {
    let ids = ids!(db::query!(
        "SELECT id FROM series WHERE score IS NOT NULL AND status <> 'upcoming' \
         ORDER BY score DESC, watchers_count DESC LIMIT {limit}"
    ));
    by_ids(ids).await
}

/// Series that share the first genre, most watched first.
pub async fn similar(series: &Series, limit: i64) -> laravel::Result<Vec<Series>> {
    let Some(genre) = series.genres.0.first() else {
        return Ok(Vec::new());
    };
    let genre = serde_json::json!([genre]).to_string();
    let id = series.id;
    let ids = ids!(db::query!(
        "SELECT id FROM series WHERE genres @> {genre}::jsonb AND id <> {id} \
         ORDER BY watchers_count DESC, id LIMIT {limit}"
    ));
    by_ids(ids).await
}

/// One of the twelve most-watched series that has a synopsis, a different one each day.
pub async fn featured() -> laravel::Result<Option<Series>> {
    let ids = ids!(db::query!(
        "SELECT id FROM series WHERE synopsis IS NOT NULL AND status <> 'upcoming' \
         ORDER BY watchers_count DESC, id LIMIT 12"
    ));
    if ids.is_empty() {
        return Ok(None);
    }
    let day = laravel::now().timestamp().as_second() / 86_400;
    let pick = ids[(day.rem_euclid(ids.len() as i64)) as usize];

    Series::query().filter(Series::id.eq(pick)).first().await
}

/// What a fan is part-way through, most recently touched first, with how far they've got.
pub async fn continue_watching(user_id: i64, limit: i64) -> laravel::Result<Vec<(Series, i32)>> {
    let rows = db::query!(
        "SELECT series_id, progress FROM watchlist_entries \
         WHERE user_id = {user_id} AND status = 'watching' ORDER BY updated_at DESC LIMIT {limit}"
    )
    .select()
    .await?;
    let progress: Vec<(i64, i32)> = rows
        .iter()
        .map(|row| Ok((row.try_get::<i64>(0)?, row.try_get::<i32>(1)?)))
        .collect::<laravel::Result<_>>()?;
    let series = by_ids(progress.iter().map(|(id, _)| *id).collect()).await?;

    Ok(series
        .into_iter()
        .filter_map(|item| {
            let seen = progress.iter().find(|(id, _)| *id == item.id)?.1;
            Some((item, seen))
        })
        .collect())
}

/// Rows for `ids`, in the order given.
pub async fn by_ids(ids: Vec<i64>) -> laravel::Result<Vec<Series>> {
    let mut series = Series::query().filter(Series::id.is_in(ids.clone())).get().await?;
    series.sort_by_key(|item| ids.iter().position(|id| *id == item.id));
    Ok(series)
}
