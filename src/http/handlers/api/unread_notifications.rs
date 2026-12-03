use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::notifications;
use crate::models::User;

/// How many notifications the fan hasn't read, up to 100. Cheap enough for the app to poll and
/// for the website's header to ask after a write.
pub async fn show(Authenticated(fan): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "unread": notifications::unread(fan.id).await? })))
}
