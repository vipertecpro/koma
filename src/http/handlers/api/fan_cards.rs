use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::fan_cards::card;
use crate::models::User;

/// The signed-in fan's own card, for the app to show at a convention.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    Ok(Json(json!({ "card": card(&user).await? })))
}
