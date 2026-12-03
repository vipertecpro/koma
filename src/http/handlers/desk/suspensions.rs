use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, decisions, moderation};
use crate::models::{DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Suspension {
    #[validate(required, min_value(1), max_value(365))]
    days: i64,
    #[validate(required, max_length(500))]
    reason: String,
}

/// Suspends a fan and signs them out everywhere. Track B (safety): the suspension, its decision
/// (which answers anyone who reported their profile) and the audit entry stand or fall together.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    user: User,
    request: ValidRequest<Suspension>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    let reason = request.reason.trim();
    db::transaction(async |_| {
        moderation::suspend(user.id, request.days, reason).await?;
        decisions::record(
            &staff,
            "user",
            user.id,
            user.id,
            "suspended",
            reason,
            Some(request.days),
        )
        .await?;
        audit::record(
            &staff,
            "person.suspended",
            ("user", user.id),
            json!({ "days": request.days, "reason": reason }),
            Some(request.request()),
        )
        .await
    })
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("@{} is suspended for {} days.", user.handle, request.days),
    ))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    db::transaction(async |_| {
        moderation::lift_suspension(user.id).await?;
        decisions::reverse_for(&staff, user.id, "suspended").await?;
        audit::record(
            &staff,
            "person.unsuspended",
            ("user", user.id),
            json!({}),
            Some(&request),
        )
        .await
    })
    .await?;

    Ok(Redirect::back().with("status", format!("@{}'s suspension is lifted.", user.handle)))
}
