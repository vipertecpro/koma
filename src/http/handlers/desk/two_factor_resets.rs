use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, User};

/// For someone who lost their phone and their recovery codes, once support has checked it's them.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    mut user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate_people, ()).await?;

    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;
    audit::record(
        &staff,
        "person.two_factor_reset",
        ("user", user.id),
        json!({}),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{}'s two-step sign-in is off.", user.handle)))
}
