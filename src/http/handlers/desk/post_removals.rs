use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, posts};
use crate::models::{DeskPolicy, Post, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Removal {
    #[validate(required, max_length(300))]
    reason: String,
}

/// Takes a post down. Its author still sees it, with the reason, and staff can restore it.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    post: Post,
    request: ValidRequest<Removal>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::remove_post, &post).await?;

    let reason = request.reason.trim();
    if posts::remove(&staff, &post, reason).await? {
        audit::record(
            &staff,
            "post.removed",
            ("post", post.id),
            json!({ "author_id": post.user_id, "reason": reason }),
            Some(request.request()),
        )
        .await?;
    }

    Ok(Redirect::back().with("status", "Post removed."))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    post: Post,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::remove_post, &post).await?;

    if posts::restore(&post).await? {
        audit::record(
            &staff,
            "post.restored",
            ("post", post.id),
            json!({ "author_id": post.user_id }),
            Some(&request),
        )
        .await?;
    }

    Ok(Redirect::back().with("status", "Post restored."))
}
