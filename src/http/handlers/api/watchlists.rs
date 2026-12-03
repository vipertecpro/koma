use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{blocks, watchlist};
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

/// `GET /users/{handle}/watchlist`: a fan's watchlist, the same lines and the same rule as
/// `/@handle/watchlist` (a banned fan's is gone, and a block either way answers 404), fifty at a
/// time by keyset cursor.
pub async fn index(
    Authenticated(me): Authenticated<User>,
    user: User,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    blocks::refuse_if_hidden(Some(&me), &user).await?;

    let (lines, next) = watchlist::lines(user.id, cursor.before.as_deref(), 50).await?;

    Ok(Json(json!({ "data": lines, "next": next })))
}
