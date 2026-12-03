use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::actions::blocks;
use crate::models::User;

/// Settings → Safety: everyone you've blocked or muted, each a button away from undone.
pub async fn show(Authenticated(me): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Settings/Safety",
        props! {
            blocked => blocks::blocked_by_me(me.id).await?,
            muted => blocks::muted_by_me(me.id).await?,
            limit => blocks::LIST_LIMIT,
        },
    ))
}
