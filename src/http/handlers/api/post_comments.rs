use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments::{self, CommentCard, CommentForm, Comments};
use crate::actions::posts::{self, Reader};
use crate::models::{Post, User};

#[laravel::query]
pub struct Page {
    /// Uncovers spoilers the fan chose to see, as on the post itself.
    #[default]
    show: bool,
    before: Option<i64>,
}

/// A post's comments, newest first, each with its first replies.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Query(page): Query<Page>,
) -> laravel::Result<Json<Comments>> {
    let Some(post) = posts::find(id, Reader::Fan(Some(user.id)), page.show).await? else {
        return Err(laravel::abort(404));
    };

    Ok(Json(comments::on_post(&post, Some(user.id), page.before).await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    post: Post,
    Valid(form): Valid<CommentForm>,
) -> laravel::Result<Json<CommentCard>> {
    let post = comments::open_post(post.id, &user).await?;
    // Track B (safety): a held comment comes back with `removed.held`, which only its author sees.
    let id = comments::write(&user, post.id, None, form).await?.id;

    comments::find(id, Reader::Fan(Some(user.id)))
        .await?
        .map(Json)
        .ok_or_else(|| laravel::abort(404))
}
