use laravel::auth::{Authenticated, RememberToken};
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, User};

/// Signs a person out of every browser and every mobile device at once.
pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate_people, ()).await?;

    let user_id = user.id;
    let sessions = db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;
    let devices = db::query!("DELETE FROM api_tokens WHERE user_id = {user_id}")
        .delete()
        .await?;
    update!(user {
        remember_token: None::<RememberToken>
    })
    .await?;
    audit::record(
        &staff,
        "person.signed_out",
        ("user", user.id),
        json!({ "sessions": sessions, "devices": devices }),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{} is signed out everywhere.", user.handle)))
}
