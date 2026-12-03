use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments::{self, CommentForm};
use crate::actions::rules;
use crate::http::handlers::comments::{Reveal, back_to};
use crate::models::{Comment, User};

/// Replies in a comment's thread. Replying to a reply joins the same thread; the page then
/// reloads just that thread.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Query(reveal): Query<Reveal>,
    Valid(form): Valid<CommentForm>,
) -> laravel::Result<Redirect> {
    let thread = comments::open_thread(&comment, &user).await?;
    let written = comments::write(&user, thread.post_id, Some(&thread), form).await?;

    // Track B (safety): a reply the rules hold says so.
    let back = Redirect::to(back_to(thread.post_id, Some(thread.id), reveal));
    Ok(match written.held {
        true => back.with("status", rules::HELD_MESSAGE),
        false => back,
    })
}
