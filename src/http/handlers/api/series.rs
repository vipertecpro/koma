use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::watchlist::{self, Status};
use crate::actions::{pilgrimage, spoilers};
use crate::http::resources::{EpisodeLine, SeriesCard};
use crate::models::{Episode, Series, User};

#[laravel::query]
pub struct Filters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    #[default = 1]
    #[validate(min_value(1), max_value(500))]
    page: u32,
}

pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Json<serde_json::Value>> {
    let q = filters.q.trim().to_lowercase();
    let offset = i64::from(filters.page - 1) * 24;
    let ids: Vec<i64> = db::query!(
        "SELECT id FROM series WHERE ({q} = '' OR lower(title) LIKE '%' || {q} || '%') \
         ORDER BY watchers_count DESC, id LIMIT 25 OFFSET {offset}"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    let mut series = Series::query().filter(Series::id.is_in(ids.clone())).get().await?;
    series.sort_by_key(|item| ids.iter().position(|id| *id == item.id));
    let has_more = series.len() > 24;
    let data: Vec<SeriesCard> = series.iter().take(24).map(SeriesCard::from).collect();

    Ok(Json(
        json!({ "data": data, "page": filters.page, "has_more": has_more }),
    ))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    series: Series,
) -> laravel::Result<Json<serde_json::Value>> {
    let episodes = Episode::query()
        .filter(Episode::series_id.eq(series.id))
        .order_by(Episode::number.asc())
        .get()
        .await?;
    let entry = watchlist::entry(user.id, series.id).await?;
    let now = laravel::now().timestamp();
    let covered: Vec<i32> = episodes
        .iter()
        .filter(|episode| {
            spoilers::is_covered(
                entry.as_ref().map(|entry| entry.progress()),
                episode.number,
                episode.aired_at,
                series.spoiler_window_days,
                now,
            )
        })
        .map(|episode| episode.number)
        .collect();

    let cast = crate::http::handlers::characters::cast(series.id, 16).await?;

    Ok(Json(json!({
        "series": SeriesCard::from(&series),
        "synopsis": series.synopsis,
        "synopsis_url": series.synopsis_url,
        "tags": series.tags.0,
        "cast": cast,
        "places": pilgrimage::places(series.id, Some(&user)).await?,
        "episodes": episodes.iter().map(EpisodeLine::from).collect::<Vec<_>>(),
        "entry": entry,
        "covered": covered,
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct EntryInput {
    #[validate(required)]
    status: String,
    #[serde(default)]
    progress: i32,
    #[validate(min_value(1), max_value(10))]
    score: Option<i16>,
}

pub async fn update_entry(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Valid(input): Valid<EntryInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(status) = Status::parse(&input.status) else {
        invalid!(status => "Choose watching, completed, planned, paused or dropped.");
    };
    let entry = watchlist::save(&user, &series, status, input.progress, input.score).await?;

    Ok(Json(json!({ "entry": entry })))
}

pub async fn watched(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Params((_, number)): Params<(String, i32)>,
) -> laravel::Result<Json<serde_json::Value>> {
    if number < 1 || number > series.episodes_count {
        return Err(laravel::abort(404));
    }
    let entry = watchlist::mark_watched(&user, &series, number).await?;

    Ok(Json(json!({ "entry": entry })))
}
