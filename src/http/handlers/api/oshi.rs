use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{birthdays, oshi};
use crate::http::handlers::characters::bonds;
use crate::http::resources::CharacterCard;
use crate::models::{Character, User};

/// Makes the character the fan's 推し, and answers with the character and their bonds as they are now.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<serde_json::Value>> {
    oshi::choose(&user, &character).await?;

    answer(user.id, character.id).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<serde_json::Value>> {
    oshi::release(&user).await?;

    answer(user.id, character.id).await
}

pub(super) async fn answer(user_id: i64, character_id: i64) -> laravel::Result<Json<serde_json::Value>> {
    let user = User::query().filter(User::id.eq(user_id)).first().await?;
    let character = Character::query()
        .filter(Character::id.eq(character_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(Json(json!({
        "character": CharacterCard::from(&character),
        "bonds": bonds(&character, user.as_ref(), birthdays::today()?).await?,
    })))
}
