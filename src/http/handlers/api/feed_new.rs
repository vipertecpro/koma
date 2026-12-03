use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::feed::{self, Fresh};
use crate::models::User;

#[laravel::query]
pub struct Since {
    since: Option<i64>,
}

/// "Anything new?" for the app: how many feed posts are newer than the top one it shows. Without
/// `since` every post counts, so an empty feed learns that something arrived.
pub async fn show(
    Authenticated(viewer): Authenticated<User>,
    Query(since): Query<Since>,
) -> laravel::Result<Json<Fresh>> {
    Ok(Json(feed::fresh(&viewer, since.since.unwrap_or(0)).await?))
}
