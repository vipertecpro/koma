use laravel::prelude::*;
use serde_json::json;

use crate::actions::watchlist;
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

/// `GET /users/{handle}/watchlist`: a fan's watchlist, the same lines and the same rule as
/// `/@handle/watchlist` (a banned fan's is gone), fifty at a time by keyset cursor.
pub async fn index(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    // track B: block filter goes here (a fan who blocked the reader answers 404)

    let (lines, next) = watchlist::lines(user.id, cursor.before.as_deref(), 50).await?;

    Ok(Json(json!({ "data": lines, "next": next })))
}
