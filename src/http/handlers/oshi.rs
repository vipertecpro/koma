use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::oshi;
use crate::models::{Character, User};

/// Makes the character the fan's 推し, in place of any other.
pub async fn update(Authenticated(user): Authenticated<User>, character: Character) -> laravel::Result<Redirect> {
    oshi::choose(&user, &character).await?;

    Ok(Redirect::back().with("status", format!("{} is your 推し now.", character.name)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, _character: Character) -> laravel::Result<Redirect> {
    oshi::release(&user).await?;

    Ok(Redirect::back())
}
