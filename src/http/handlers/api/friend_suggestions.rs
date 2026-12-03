use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::friends;
use crate::models::User;

/// `GET /me/suggestions`: up to twelve people to follow, each with the reason.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    Ok(Json(json!({ "data": friends::suggestions(user.id, 12).await? })))
}
