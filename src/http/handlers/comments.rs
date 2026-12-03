use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments;
use crate::models::{Comment, CommentPolicy, User};

/// Where the reader was: whether they had uncovered the post's spoilers, so coming back after
/// commenting doesn't cover them again, and after a reply, the last reply of the thread they
/// already had, so the thread reloads from there rather than from its start.
#[laravel::query]
pub struct Reveal {
    #[default]
    show: bool,
    after: Option<i64>,
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Query(reveal): Query<Reveal>,
) -> laravel::Result<Redirect> {
    user.authorize(CommentPolicy::delete, &comment).await?;
    comments::delete(&comment).await?;

    Ok(Redirect::to(back_to(comment.post_id, None, reveal)))
}

/// The post page again, with the thread to reload when there is one.
pub fn back_to(post_id: i64, thread: Option<i64>, reveal: Reveal) -> String {
    let query = [
        thread.map(|thread| format!("thread={thread}")),
        thread.and(reveal.after).map(|after| format!("after={after}")),
        reveal.show.then(|| "show=1".to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("&");

    match query.is_empty() {
        true => format!("/p/{post_id}"),
        false => format!("/p/{post_id}?{query}"),
    }
}
