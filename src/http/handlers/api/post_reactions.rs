use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::posts;
use crate::actions::reactions::{self, ReactionForm, Reactions, Subject};
use crate::models::{Post, User};

/// Reacts to a post, or changes the reaction, and answers with the post's reactions now. The
/// website's reaction bar calls this too, so both doors share one rule.
pub async fn store(
    Authenticated(fan): Authenticated<User>,
    post: Post,
    Valid(form): Valid<ReactionForm>,
) -> laravel::Result<Json<Reactions>> {
    posts::open(post.id, &fan).await?;
    let subject = Subject::Post(post.id);
    reactions::react(&fan, subject, &form.kind).await?;
    // Track A, area 3: when `react` returns true, the post's author is notified here.

    Ok(Json(reactions::of(&fan, subject).await?))
}

pub async fn destroy(Authenticated(fan): Authenticated<User>, post: Post) -> laravel::Result<Json<Reactions>> {
    posts::open(post.id, &fan).await?;
    let subject = Subject::Post(post.id);
    reactions::unreact(&fan, subject).await?;

    Ok(Json(reactions::of(&fan, subject).await?))
}
