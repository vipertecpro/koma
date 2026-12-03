use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::posts::{self, Feed};
use crate::actions::saved_posts;
use crate::models::{Post, User};

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// The fan's own saved posts, newest saved first. Always the token's owner: nothing in the
/// request can name another fan.
pub async fn index(
    Authenticated(fan): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Feed>> {
    Ok(Json(saved_posts::page(&fan, cursor.before).await?))
}

/// Saves a post the fan can see. The website's save button calls this too.
pub async fn store(Authenticated(fan): Authenticated<User>, post: Post) -> laravel::Result<Json<Value>> {
    posts::open(post.id, &fan).await?;
    saved_posts::save(&fan, post.id).await?;

    Ok(Json(json!({ "saved": true })))
}

/// Unsaves a post. Works even after the post was removed or its author banned, so a fan can
/// always tidy their own list.
pub async fn destroy(Authenticated(fan): Authenticated<User>, post: Post) -> laravel::Result<Json<Value>> {
    saved_posts::unsave(&fan, post.id).await?;

    Ok(Json(json!({ "saved": false })))
}
