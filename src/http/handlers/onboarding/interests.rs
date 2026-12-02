use laravel::auth::Authenticated;
use laravel::db::Json;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::User;
use crate::support::genres;

#[laravel::input]
#[validate(authenticated)]
pub struct Interests {
    #[serde(default)]
    #[validate(max_items(12))]
    genres: Vec<String>,
}

/// Saves the chosen genres and finishes onboarding. Skipping sends an empty list.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Interests>,
) -> laravel::Result<Redirect> {
    let chosen: Vec<String> = form
        .genres
        .into_iter()
        .filter(|genre| genres::is_known(genre))
        .collect();

    update!(user {
        favourite_genres: Json(chosen),
        onboarded_at: laravel::now(),
    })
    .await?;

    Ok(redirect!(home::show))
}
