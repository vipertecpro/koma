use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::{audit, explore, hashtags};
use crate::models::{DeskPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Hiding {
    #[validate(required, max_length(300))]
    reason: String,
}

/// Hides a tag: its page answers not found and it never trends, while its posts stay up. The
/// hiding and its audit entry stand or fall together.
pub async fn store(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Hiding>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate_tags, ()).await?;

    let reason = request.reason.trim();
    db::transaction(async |_| {
        if hashtags::hide(&staff, id, reason).await? {
            audit::record(
                &staff,
                "tag.hidden",
                ("hashtag", id),
                json!({ "reason": reason }),
                Some(request.request()),
            )
            .await?;
        }

        Ok(())
    })
    .await?;
    // A hidden tag leaves /explore now, not when the cached page runs out.
    explore::forget().await?;

    Ok(Redirect::back().with("status", "Tag hidden."))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate_tags, ()).await?;

    db::transaction(async |_| {
        if hashtags::unhide(id).await? {
            audit::record(&staff, "tag.shown", ("hashtag", id), json!({}), Some(&request)).await?;
        }

        Ok(())
    })
    .await?;
    explore::forget().await?;

    Ok(Redirect::back().with("status", "Tag shown again."))
}
