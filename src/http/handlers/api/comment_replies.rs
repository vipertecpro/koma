use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments::{self, CommentCard, CommentForm, Replies};
use crate::actions::posts::{self, Reader};
use crate::models::{Comment, User};

#[laravel::query]
pub struct Page {
    #[default]
    show: bool,
    after: Option<i64>,
}

/// A thread's replies, oldest first. Only a thread's first comment has replies to list.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Query(page): Query<Page>,
) -> laravel::Result<Json<Replies>> {
    let reader = Reader::Fan(Some(user.id));
    if comment.parent_id.is_some() || comments::find(comment.id, reader).await?.is_none() {
        return Err(laravel::abort(404));
    }
    let Some(post) = posts::find(comment.post_id, reader, page.show).await? else {
        return Err(laravel::abort(404));
    };

    Ok(Json(
        comments::in_thread(&comment, &post, Some(user.id), page.after).await?,
    ))
}

/// Replies in the thread; replying to a reply joins the same thread.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Valid(form): Valid<CommentForm>,
) -> laravel::Result<Json<CommentCard>> {
    let thread = comments::open_thread(&comment, &user).await?;
    // Track B (safety): a held reply comes back with `removed.held`, which only its author sees.
    let id = comments::write(&user, thread.post_id, Some(&thread), form).await?.id;

    comments::find(id, Reader::Fan(Some(user.id)))
        .await?
        .map(Json)
        .ok_or_else(|| laravel::abort(404))
}
