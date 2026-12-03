use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::browse::{self, BrowseQuery, Sort};
use crate::actions::watchlist;
use crate::actions::{pilgrimage, spoilers};
use crate::http::resources::{EpisodeLine, SeriesCard};
use crate::models::{Episode, Series, User};

/// The same lists as the website's Browse, with the same parameters. Old calls with only `q` and
/// `page` get what they always did.
pub async fn index(Query(query): Query<BrowseQuery>) -> laravel::Result<Json<serde_json::Value>> {
    let browse = query.parse();
    let listing = browse::list(&browse).await?;
    let letters = match browse.sort {
        Sort::Title => Some(browse::letters(&browse).await?),
        _ => None,
    };

    Ok(Json(json!({
        "data": listing.series,
        "page": listing.page,
        "has_more": listing.has_more,
        "filters": browse,
        "letters": letters,
    })))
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

    let cast = crate::actions::characters::cast(series.id, 16).await?;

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
