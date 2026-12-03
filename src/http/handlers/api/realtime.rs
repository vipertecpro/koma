use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

/// Where the app's web view connects, and the fan's own channel. Realtime is null while the
/// server isn't broadcasting; the app then refetches whenever it comes back to the front.
pub async fn show(Authenticated(me): Authenticated<User>) -> Json<serde_json::Value> {
    Json(json!({
        "realtime": crate::config::realtime::client(),
        "channel": format!("private-users.{}", me.id),
    }))
}
