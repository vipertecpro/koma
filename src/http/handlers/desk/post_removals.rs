use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, decisions, post_pictures, posts};
use crate::models::{DeskPolicy, Post, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Removal {
    #[validate(required, max_length(300))]
    reason: String,
}

/// Takes a post down. Its author still sees it, with the reason, and staff can restore it. Its
/// pictures leave the public disk, so their addresses stop working wherever they were shared.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    post: Post,
    request: ValidRequest<Removal>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::remove_post, &post).await?;

    let reason = request.reason.trim();
    // The removal and its audit entry stand or fall together.
    db::transaction(async |_| {
        if posts::remove(&staff, &post, reason).await? {
            // Track B (safety): a removal is a decision, so whoever reported the post hears of it
            // and its author can see it in Settings → Safety.
            decisions::record(&staff, "post", post.id, post.user_id, "removed", reason, None).await?;
            audit::record(
                &staff,
                "post.removed",
                ("post", post.id),
                json!({ "author_id": post.user_id, "reason": reason }),
                Some(request.request()),
            )
            .await?;
        }

        Ok(())
    })
    .await?;
    // Even when it was already removed: this finishes a removal whose pictures didn't all move.
    post_pictures::withhold(&[post.id]).await?;

    Ok(Redirect::back().with("status", "Post removed."))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    post: Post,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::restore_post, &post).await?;

    db::transaction(async |_| {
        if posts::restore(&post).await? {
            // Track B (safety): the removal no longer stands.
            decisions::reverse(&staff, "post", post.id, "removed").await?;
            audit::record(
                &staff,
                "post.restored",
                ("post", post.id),
                json!({ "author_id": post.user_id }),
                Some(&request),
            )
            .await?;
        }

        Ok(())
    })
    .await?;
    post_pictures::release(&[post.id]).await?;

    Ok(Redirect::back().with("status", "Post restored."))
}
