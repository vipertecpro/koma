use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, decisions, moderation, post_pictures};
use crate::models::{DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Ban {
    #[validate(required, max_length(500))]
    reason: String,
}

/// A ban also signs the person out everywhere, so it takes effect on their next request, and
/// takes their posts' pictures off the public disk along with the posts. Track B (safety): the
/// ban, its decision and the audit entry stand or fall together; pictures move after.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    user: User,
    request: ValidRequest<Ban>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    if user.id == staff.id {
        return Ok(Redirect::back().with("status", "You can't ban yourself."));
    }

    let reason = request.reason.trim();
    db::transaction(async |_| {
        moderation::ban(user.id, reason).await?;
        decisions::record(&staff, "user", user.id, user.id, "banned", reason, None).await?;
        audit::record(
            &staff,
            "person.banned",
            ("user", user.id),
            json!({ "reason": reason }),
            Some(request.request()),
        )
        .await
    })
    .await?;
    post_pictures::withhold(&post_pictures::of_author(user.id).await?).await?;

    Ok(Redirect::back().with("status", format!("@{} is banned.", user.handle)))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    db::transaction(async |_| {
        moderation::lift_ban(user.id).await?;
        decisions::reverse_for(&staff, user.id, "banned").await?;
        audit::record(&staff, "person.unbanned", ("user", user.id), json!({}), Some(&request)).await
    })
    .await?;
    post_pictures::release(&post_pictures::of_author(user.id).await?).await?;

    Ok(Redirect::back().with("status", format!("@{} is no longer banned.", user.handle)))
}
