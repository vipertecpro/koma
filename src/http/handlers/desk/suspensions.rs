use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, tokens};
use crate::models::{DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Suspension {
    #[validate(required, min_value(1), max_value(365))]
    days: i64,
    #[validate(required, max_length(500))]
    reason: String,
}

pub async fn store(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: ValidRequest<Suspension>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    let until = laravel::now().timestamp() + (request.days * 24).hours();
    update!(user {
        suspended_until: until,
        moderation_note: &request.reason
    })
    .await?;
    let user_id = user.id;
    db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;
    tokens::revoke_all(user_id).await?;
    audit::record(
        &staff,
        "person.suspended",
        ("user", user.id),
        json!({ "days": request.days, "reason": request.reason }),
        Some(request.request()),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("@{} is suspended for {} days.", user.handle, request.days),
    ))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    update!(user {
        suspended_until: None::<Timestamp>
    })
    .await?;
    audit::record(
        &staff,
        "person.unsuspended",
        ("user", user.id),
        json!({}),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{}'s suspension is lifted.", user.handle)))
}
