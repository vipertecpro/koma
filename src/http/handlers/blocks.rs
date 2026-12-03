use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::blocks;
use crate::models::User;

/// Blocking from someone's profile. A block that the other fan placed first answers 404, as their
/// profile does, so this can't be used to find out who has blocked you.
pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    if blocks::relation(me.id, user.id).await?.blocked_by {
        return Err(laravel::abort(404));
    }
    blocks::block(&me, &user).await?;

    Ok(Redirect::back().with(
        "status",
        format!("You blocked @{}. Neither of you will see the other.", user.handle),
    ))
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    blocks::unblock(&me, &user).await?;

    Ok(Redirect::back().with("status", format!("You unblocked @{}.", user.handle)))
}
