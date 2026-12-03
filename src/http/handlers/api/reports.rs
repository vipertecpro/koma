use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::reports::{self, Filed, ReportForm};
use crate::models::User;

/// `GET /reports/reasons`: the reasons a fan can pick, in order, so the app's sheet never drifts
/// from the website's.
pub async fn reasons() -> Json<serde_json::Value> {
    let reasons: Vec<_> = reports::REASONS
        .iter()
        .map(|(key, label)| json!({ "key": key, "label": label }))
        .collect();

    Json(json!({ "data": reasons, "note_limit": reports::NOTE_LIMIT }))
}

/// `POST /reports`: `{ target_type, target_id, reason, note? }`. Answers 201 for a new report and
/// 200 when this fan already has one open about the same thing, each with the line to show.
pub async fn store(
    Authenticated(me): Authenticated<User>,
    Valid(form): Valid<ReportForm>,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let filed = reports::file(&me, &form).await?;
    let status = match filed {
        Filed::New => StatusCode::CREATED,
        Filed::Already => StatusCode::OK,
    };

    Ok((
        status,
        Json(json!({ "reported": true, "already": filed == Filed::Already, "message": filed.message() })),
    ))
}

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// `GET /me/reports?before=`: the signed-in fan's own reports, newest first, thirty at a time,
/// without who decided. `next` is the cursor for the page after, or null at the end.
pub async fn index(
    Authenticated(me): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    let page = reports::mine(me.id, cursor.before).await?;

    Ok(Json(json!({ "data": page.reports, "next": page.next })))
}
