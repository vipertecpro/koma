use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::birthdays;
use crate::models::{Character, User};

/// Wishes the character a happy birthday. Only on the day, in Japan.
pub async fn store(Authenticated(user): Authenticated<User>, character: Character) -> laravel::Result<Redirect> {
    if !birthdays::wish(&user, &character, birthdays::today()?).await? {
        return Err(laravel::abort(422));
    }

    Ok(Redirect::back())
}
