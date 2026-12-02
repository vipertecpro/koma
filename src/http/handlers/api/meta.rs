use laravel::prelude::*;
use serde_json::json;

/// What the mobile app and other clients check first: which API they are talking to.
pub async fn show() -> Json<serde_json::Value> {
    Json(json!({
        "app": laravel::config().app.name,
        "api": "v1",
        "version": env!("CARGO_PKG_VERSION"),
        "laravel_rust": laravel::VERSION,
    }))
}
