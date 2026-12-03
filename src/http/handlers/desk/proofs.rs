use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::reports;
use crate::models::{DeskPolicy, User};

/// The Proof desk's queue: open reports grouped by what they're about, urgent reasons first.
pub async fn index(Authenticated(staff): Authenticated<User>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;

    Ok(inertia::render(
        "Desk/Proofs/Index",
        props! {
            queue => reports::queue().await?,
            waiting => reports::open_count().await?,
            limit => reports::QUEUE_LIMIT,
        },
    ))
}
