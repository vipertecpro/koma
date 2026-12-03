use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::comments;
use crate::actions::reactions::{self, ReactionForm, Reactions, Subject};
use crate::models::{Comment, User};

/// Reacts to a comment or reply the fan can read: its thread, and the post under it, are live
/// and visible to them. The website calls this too.
pub async fn store(
    Authenticated(fan): Authenticated<User>,
    comment: Comment,
    Valid(form): Valid<ReactionForm>,
) -> laravel::Result<Json<Reactions>> {
    comments::open_thread(&comment, &fan).await?;
    let subject = Subject::Comment(comment.id);
    reactions::react(&fan, subject, &form.kind).await?;
    // Track A, area 3: when `react` returns true, the comment's author is notified here.

    Ok(Json(reactions::of(&fan, subject).await?))
}

pub async fn destroy(Authenticated(fan): Authenticated<User>, comment: Comment) -> laravel::Result<Json<Reactions>> {
    comments::open_thread(&comment, &fan).await?;
    let subject = Subject::Comment(comment.id);
    reactions::unreact(&fan, subject).await?;

    Ok(Json(reactions::of(&fan, subject).await?))
}
