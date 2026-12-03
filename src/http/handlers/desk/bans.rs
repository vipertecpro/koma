use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, post_pictures};
use crate::models::{DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Ban {
    #[validate(required, max_length(500))]
    reason: String,
}

/// A ban also signs the person out everywhere, so it takes effect on their next request, and
/// takes their posts' pictures off the public disk along with the posts.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: ValidRequest<Ban>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    if user.id == staff.id {
        return Ok(Redirect::back().with("status", "You can't ban yourself."));
    }

    update!(user {
        banned_at: laravel::now(),
        moderation_note: &request.reason
    })
    .await?;
    let user_id = user.id;
    db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM api_tokens WHERE user_id = {user_id}")
        .delete()
        .await?;
    audit::record(
        &staff,
        "person.banned",
        ("user", user.id),
        json!({ "reason": request.reason }),
        Some(request.request()),
    )
    .await?;
    post_pictures::withhold(&post_pictures::of_author(user.id).await?).await?;

    Ok(Redirect::back().with("status", format!("@{} is banned.", user.handle)))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate, &user).await?;

    update!(user {
        banned_at: None::<Timestamp>
    })
    .await?;
    audit::record(&staff, "person.unbanned", ("user", user.id), json!({}), Some(&request)).await?;
    post_pictures::release(&post_pictures::of_author(user.id).await?).await?;

    Ok(Redirect::back().with("status", format!("@{} is no longer banned.", user.handle)))
}
