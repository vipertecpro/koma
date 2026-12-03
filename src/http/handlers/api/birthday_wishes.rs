use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::birthdays;
use crate::actions::characters::{self, CharacterWithBonds};
use crate::models::{Character, User};

/// Wishes the character a happy birthday. Only on the day, in Japan.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<CharacterWithBonds>> {
    if !birthdays::wish(&user, &character, birthdays::today()?).await? {
        invalid!(character => "It isn't their birthday today.");
    }

    Ok(Json(characters::with_bonds(user.id, character.id).await?))
}
