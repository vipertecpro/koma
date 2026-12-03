use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::profiles::{ProfileForm, save};
use crate::http::resources::Profile;
use crate::models::User;

/// `POST /me/profile` (multipart): name, handle, bio, pronouns, links, photo and cover, through the
/// website's form. Photos are decoded and redrawn in Rust, which drops their camera data and GPS.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Json<serde_json::Value>> {
    save(&mut user, form).await?;

    Ok(Json(json!({ "profile": Profile::from(&user) })))
}
