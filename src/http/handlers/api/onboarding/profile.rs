use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::profiles::{self, ProfileForm};
use crate::http::handlers::api::onboarding::refuse_if_unverified;
use crate::http::resources::Profile;
use crate::models::User;

/// `POST /me/onboarding/profile`: the welcome step's photo, cover, name and bio, with the same form
/// and picture handling as `/welcome/profile` and Settings. Optional: the app may skip to interests.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Json<serde_json::Value>> {
    refuse_if_unverified(&user)?;
    profiles::save(&mut user, form).await?;

    Ok(Json(json!({ "profile": Profile::from(&user) })))
}
