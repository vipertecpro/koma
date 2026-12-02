use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::discovery;
use crate::http::resources::SeriesCard;
use crate::models::{Series, User};

/// What the app's home screen shows: where the fan left off, today's featured series, and
/// the rails everyone sees. One request, so a phone on a slow network draws home in one go.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    let cards = |series: Vec<Series>| series.iter().map(SeriesCard::from).collect::<Vec<_>>();
    let continuing: Vec<serde_json::Value> = discovery::continue_watching(user.id, 12)
        .await?
        .iter()
        .map(|(series, progress)| json!({ "series": SeriesCard::from(series), "progress": progress }))
        .collect();
    let featured = discovery::featured().await?.map(|series| {
        json!({
            "series": SeriesCard::from(&series),
            "synopsis": series.synopsis,
            "synopsis_url": series.synopsis_url,
        })
    });

    Ok(Json(json!({
        "featured": featured,
        "continuing": continuing,
        "popular": cards(discovery::popular(18).await?),
        "airing": cards(discovery::airing(18).await?),
        "top_rated": cards(discovery::top_rated(18).await?),
    })))
}
