use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::airing;
use crate::http::resources::SeriesBrief;
use crate::models::User;

/// The next episode of each airing series the fan follows, for the app's episode-day reminders.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    let upcoming: Vec<_> = airing::upcoming(&user, laravel::now().timestamp())
        .await?
        .into_iter()
        .map(|(row, number, at)| {
            json!({
                "series": SeriesBrief {
                    slug: row.slug,
                    title: row.title,
                    title_native: row.title_native,
                    theme_colour: row.theme_colour,
                    cover_url: row.cover_url,
                },
                "number": number,
                "expected_at": at,
            })
        })
        .collect();

    Ok(Json(json!({ "upcoming": upcoming })))
}
