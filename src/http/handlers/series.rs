use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::browse::{self, BrowseQuery, Sort};
use crate::actions::characters;
use crate::actions::{discovery, pilgrimage, watchlist};
use crate::http::resources::{EpisodeLine, PersonSummary, SeriesCard};
use crate::models::{Episode, Series, User};

/// Browse: the catalogue by popularity, premiere, addition or title, narrowed by genre, type,
/// status, origin, letter and title search. The menu that links here is the shared `browse` prop.
pub async fn index(Query(query): Query<BrowseQuery>) -> laravel::Result<Page> {
    let browse = query.parse();
    let listing = browse::list(&browse).await?;
    let letters = match browse.sort {
        Sort::Title => Some(browse::letters(&browse).await?),
        _ => None,
    };

    Ok(inertia::render(
        "Series/Index",
        props! {
            series => listing.series,
            filters => browse,
            page => listing.page,
            has_more => listing.has_more,
            letters,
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
        "Series/Show",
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
