use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::notifications::{self, Notifications};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// The token owner's notifications, the latest activity first. Nothing in the request can name
/// another fan.
pub async fn index(
    Authenticated(fan): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Notifications>> {
    Ok(Json(notifications::page(&fan, cursor.before).await?))
}
