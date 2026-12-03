use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

/// Where a native socket would connect, once a plugin exists, and the fan's own channel. The app
/// has no socket today and polls `GET /conversations/pulse` instead. Realtime is null while the
/// server isn't broadcasting; clients then refetch whenever they come back to the front.
pub async fn show(Authenticated(me): Authenticated<User>) -> Json<serde_json::Value> {
    Json(json!({
        "realtime": crate::config::realtime::client(),
        "channel": format!("private-users.{}", me.id),
    }))
}
