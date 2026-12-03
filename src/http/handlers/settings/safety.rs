use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{blocks, reports};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// Settings → Safety: everyone you've blocked or muted, each a button away from undone, and the
/// reports you've made with where each one stands, thirty at a time.
pub async fn show(Authenticated(me): Authenticated<User>, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let page = reports::mine(me.id, cursor.before).await?;

    Ok(inertia::render(
        "Settings/Safety",
        props! {
            blocked => blocks::blocked_by_me(me.id).await?,
            muted => blocks::muted_by_me(me.id).await?,
            limit => blocks::LIST_LIMIT,
            reports => inertia::merge(page.reports),
            older_reports => page.next,
        },
    ))
}
