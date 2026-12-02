use laravel::db;
use laravel::prelude::*;
use serde_json::json;

/// Unlike `/up`, which only proves the process answers, this also proves the database does.
pub async fn show() -> Response {
    match db::query!("SELECT 1").scalar::<i32>().await {
        Ok(_) => Json(json!({ "status": "ok", "database": "ok" })).into_response(),
        Err(_) => {
            Json(json!({ "status": "degraded", "database": "down" })).with_status(StatusCode::SERVICE_UNAVAILABLE)
        }
    }
}
