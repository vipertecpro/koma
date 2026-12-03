use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::blocks;
use crate::models::User;

/// Muting is silent: the muted fan isn't told, and their profile still opens for you.
pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    blocks::refuse_if_hidden(Some(&me), &user).await?;
    blocks::mute(&me, &user).await?;

    Ok(Redirect::back().with(
        "status",
        format!(
            "You muted @{}. Their posts and comments won't show in your feeds or threads.",
            user.handle
        ),
    ))
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    blocks::unmute(&me, &user).await?;

    Ok(Redirect::back().with("status", format!("You unmuted @{}.", user.handle)))
}
