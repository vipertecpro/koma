use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::decisions;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// `GET /me/decisions?before=`: what staff decided about the signed-in fan's posts, comments and
/// account, newest first, thirty at a time: the outcome, the reason and whether it was reversed,
/// never who decided. Dismissed reports aren't listed. `next` is the cursor for the page after.
pub async fn index(
    Authenticated(me): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    let page = decisions::mine(me.id, cursor.before).await?;

    Ok(Json(json!({ "data": page.decisions, "next": page.next })))
}
