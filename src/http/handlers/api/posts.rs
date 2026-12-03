use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::posts::{self, PostCard, PostForm, Reader, draft};
use crate::models::{Post, PostPolicy, User};

#[laravel::query]
pub struct Reveal {
    #[default]
    show: bool,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Query(reveal): Query<Reveal>,
) -> laravel::Result<Json<PostCard>> {
    match posts::find(id, Reader::Fan(Some(user.id)), reveal.show).await? {
        Some(post) => Ok(Json(post)),
        None => Err(laravel::abort(404)),
    }
}

/// Publishes a post from the app's composer: the same form, rules and picture handling as the
/// website's. A post Koma's rules hold comes back with `removed.held` (track B).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PostForm>,
) -> laravel::Result<Json<PostCard>> {
    // Track C (community): a post in a club, or as a page.
    let (club, page) = crate::http::handlers::posts::posts_place(&user, &form).await?;
    let mut draft = draft(&user, form).await?;
    draft.club = club;
    draft.page = page;
    let id = posts::publish(&user, draft).await?;

    match posts::find(id, Reader::Fan(Some(user.id)), false).await? {
        Some(post) => Ok(Json(post)),
        None => Err(laravel::abort(404)),
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Json<serde_json::Value>> {
    user.authorize(PostPolicy::delete, &post).await?;
    posts::delete(&post).await?;

    Ok(Json(json!({ "deleted": true })))
}
