use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, User};

pub async fn store(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::verify_people, ()).await?;

    update!(user {
        verified_at: laravel::now()
    })
    .await?;
    audit::record(&staff, "person.verified", ("user", user.id), json!({}), Some(&request)).await?;

    Ok(Redirect::back().with("status", format!("@{} now has a verified badge.", user.handle)))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::verify_people, ()).await?;

    update!(user {
        verified_at: None::<Timestamp>
    })
    .await?;
    audit::record(
        &staff,
        "person.unverified",
        ("user", user.id),
        json!({}),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{}'s badge is removed.", user.handle)))
}
