use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::profiles::{self, Interests};
use crate::http::handlers::home;
use crate::models::User;

/// Saves the chosen genres and finishes onboarding. Skipping sends an empty list.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Interests>,
) -> laravel::Result<Redirect> {
    profiles::save_interests(&mut user, form).await?;

    Ok(redirect!(home::show))
}
