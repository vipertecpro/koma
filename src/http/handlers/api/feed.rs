use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::feed;
use crate::actions::posts::Feed;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// The app's home feed: the same pages and the same `PostCard`s as the website. The reader is
/// always the token's owner; nothing in the request can name another fan.
pub async fn index(
    Authenticated(viewer): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Feed>> {
    Ok(Json(feed::page(&viewer, cursor.before).await?))
}
