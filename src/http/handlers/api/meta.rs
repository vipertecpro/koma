use laravel::prelude::*;
use serde_json::json;

/// What the mobile app and other clients check first: which API they are talking to, and the
/// Browse menu, so the app draws the same lists without keeping its own copy.
pub async fn show() -> Json<serde_json::Value> {
    Json(json!({
        "app": laravel::config().app.name,
        "api": "v1",
        "version": env!("CARGO_PKG_VERSION"),
        "laravel_rust": laravel::VERSION,
        "browse": crate::actions::browse::menu(),
    }))
}
