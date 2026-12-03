use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::{blocks, follows};
use crate::models::User;

pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    blocks::refuse_if_hidden(Some(&me), &user).await?;
    follows::follow(&me, &user).await?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    follows::unfollow(&me, &user).await?;

    Ok(Redirect::back())
}
