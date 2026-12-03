use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::characters::{self, CharacterWithBonds};
use crate::actions::oshi;
use crate::models::{Character, User};

/// Makes the character the fan's 推し, and answers with the character and their bonds as they are now.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<CharacterWithBonds>> {
    oshi::choose(&user, &character).await?;

    Ok(Json(characters::with_bonds(user.id, character.id).await?))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<CharacterWithBonds>> {
    oshi::release(&user).await?;

    Ok(Json(characters::with_bonds(user.id, character.id).await?))
}
