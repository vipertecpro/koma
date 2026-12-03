use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments::{self, CommentForm};
use crate::actions::rules;
use crate::http::handlers::comments::{Reveal, back_to};
use crate::models::{Post, User};

/// Comments on a post. The page reloads only its comments, newest first, so the new one is on top.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    post: Post,
    Query(reveal): Query<Reveal>,
    Valid(form): Valid<CommentForm>,
) -> laravel::Result<Redirect> {
    let post = comments::open_post(post.id, &user).await?;
    let written = comments::write(&user, post.id, None, form).await?;

    // Track B (safety): a comment the rules hold says so.
    let back = Redirect::to(back_to(post.id, None, reveal));
    Ok(match written.held {
        true => back.with("status", rules::HELD_MESSAGE),
        false => back,
    })
}
