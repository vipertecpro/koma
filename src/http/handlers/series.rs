use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{discovery, pilgrimage, watchlist};
use crate::http::handlers::characters;
use crate::http::resources::{EpisodeLine, PersonSummary, SeriesCard};
use crate::models::{Episode, Series, User};
use crate::support::genres::GENRES;

#[laravel::query]
pub struct Filters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    #[default]
    #[validate(max_length(40))]
    genre: String,
    #[default]
    #[validate(max_length(40))]
    status: String,
    #[default = 1]
    #[validate(min_value(1), max_value(500))]
    page: u32,
}

const PER_PAGE: i64 = 24;

/// The catalogue, most-watched first. Title search uses the trigram index, genres the GIN
/// index on the jsonb column.
pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let q = filters.q.trim().to_lowercase();
    let genre = serde_json::json!([filters.genre]).to_string();
    let offset = i64::from(filters.page - 1) * PER_PAGE;
    let limit = PER_PAGE + 1;
    let status = filters.status.clone();

    let ids: Vec<i64> = db::query!(
        "SELECT id FROM series \
         WHERE ({q} = '' OR lower(title) LIKE '%' || {q} || '%') \
           AND ({genre} = '[\"\"]' OR genres @> {genre}::jsonb) \
           AND ({status} = '' OR status = {status}) \
         ORDER BY watchers_count DESC, id LIMIT {limit} OFFSET {offset}"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    let has_more = ids.len() as i64 > PER_PAGE;
    let mut series = Series::query().filter(Series::id.is_in(ids.clone())).get().await?;
    series.sort_by_key(|item| ids.iter().position(|id| *id == item.id));
    let cards: Vec<SeriesCard> = series.iter().take(PER_PAGE as usize).map(SeriesCard::from).collect();

    Ok(inertia::render(
        "series/Index",
        props! {
            series => cards,
            genres => GENRES,
            filters => serde_json::json!({ "q": filters.q, "genre": filters.genre, "status": filters.status }),
            page => filters.page,
            has_more,
        },
    ))
}

pub async fn show(auth: Auth<User>, series: Series) -> laravel::Result<Page> {
    let viewer = auth.user().await?;
    let episodes = Episode::query()
        .filter(Episode::series_id.eq(series.id))
        .order_by(Episode::number.asc())
        .get()
        .await?;
    let entry = match &viewer {
        Some(viewer) => watchlist::entry(viewer.id, series.id).await?,
        None => None,
    };
    let friends = match &viewer {
        Some(viewer) => followed_watchers(viewer.id, series.id).await?,
        None => Vec::new(),
    };

    let cast = characters::cast(series.id, 16).await?;
    let similar: Vec<SeriesCard> = discovery::similar(&series, 12)
        .await?
        .iter()
        .map(SeriesCard::from)
        .collect();

    Ok(inertia::render(
        "series/Show",
        props! {
            series => SeriesCard::from(&series),
            synopsis => series.synopsis.clone(),
            synopsis_url => series.synopsis_url.clone(),
            tags => series.tags.0.clone(),
            mal_id => series.mal_id,
            episodes => episodes.iter().map(EpisodeLine::from).collect::<Vec<_>>(),
            cast,
            places => pilgrimage::places(series.id, viewer.as_ref()).await?,
            similar,
            entry,
            friends,
        },
    ))
}

/// People this fan follows who have the series on their watchlist. Both lookups walk primary
/// keys, so it stays cheap when someone follows thousands of people.
async fn followed_watchers(viewer_id: i64, series_id: i64) -> laravel::Result<Vec<PersonSummary>> {
    let ids: Vec<i64> = db::query!(
        "SELECT f.followee_id FROM follows f \
         JOIN watchlist_entries w ON w.user_id = f.followee_id AND w.series_id = {series_id} \
         WHERE f.follower_id = {viewer_id} LIMIT 8"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    Ok(User::query()
        .filter(User::id.is_in(ids))
        .get()
        .await?
        .iter()
        .map(PersonSummary::from)
        .collect())
}
