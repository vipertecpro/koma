use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::actions::notifications;
use crate::models::User;

/// Which kinds of notification the fan gets. Each switch saves on its own through
/// `PUT /settings/notifications`, the same handler as the app's.
pub async fn edit(Authenticated(fan): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Settings/Notifications",
        props! {
            settings => notifications::settings(&fan).await?,
        },
    ))
}
