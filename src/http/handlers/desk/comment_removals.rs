use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, comments, decisions};
use crate::models::{Comment, DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Removal {
    #[validate(required, max_length(300))]
    reason: String,
}

/// Takes a comment down. It disappears from the post for everyone but staff, who can restore it.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    comment: Comment,
    request: ValidRequest<Removal>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::remove_comment, &comment).await?;

    let reason = request.reason.trim();
    // The removal and its audit entry stand or fall together.
    db::transaction(async |_| {
        if comments::remove(&staff, &comment, reason).await? {
            // Track B (safety): a removal is a decision, so whoever reported the comment hears of
            // it and its author can see it in Settings → Safety.
            decisions::record(&staff, "comment", comment.id, comment.user_id, "removed", reason, None).await?;
            audit::record(
                &staff,
                "comment.removed",
                ("comment", comment.id),
                json!({ "author_id": comment.user_id, "post_id": comment.post_id, "reason": reason }),
                Some(request.request()),
            )
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(Redirect::back().with("status", "Comment removed."))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    comment: Comment,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::restore_comment, &comment).await?;

    db::transaction(async |_| {
        if comments::restore(&comment).await? {
            // Track B (safety): the removal no longer stands.
            decisions::reverse(&staff, "comment", comment.id, "removed").await?;
            audit::record(
                &staff,
                "comment.restored",
                ("comment", comment.id),
                json!({ "author_id": comment.user_id, "post_id": comment.post_id }),
                Some(&request),
            )
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(Redirect::back().with("status", "Comment restored."))
}
