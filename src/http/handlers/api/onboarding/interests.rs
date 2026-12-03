use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::profiles::{self, Interests};
use crate::actions::tokens;
use crate::http::handlers::api::onboarding::refuse_if_unverified;
use crate::http::handlers::api::setup::Setup;
use crate::http::resources::Me;
use crate::models::User;
use crate::support::permission;

/// `PUT /me/onboarding/interests`: the last welcome step, as `/welcome/interests`. It finishes
/// setup, so the setup token is traded for a full one, returned once as `token`; the old one stops
/// working.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<Interests>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (form, request) = input.into_parts();
    refuse_if_unverified(&user)?;
    profiles::save_interests(&mut user, form).await?;
    let is_staff = !permission::of(user.id).await?.is_empty();

    Ok(Json(json!({
        "user": Me::new(&user, is_staff),
        "setup": Setup::from(&user),
        "token": tokens::upgrade(&request, &user).await?,
    })))
}
