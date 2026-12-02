use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::birthdays;
use crate::http::handlers::characters::{appearances, bonds, costars};
use crate::http::resources::{CharacterDetail, SeriesCard};
use crate::models::{Character, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<serde_json::Value>> {
    let appearances = appearances(character.id).await?;
    let costars = costars(&character, &appearances).await?;
    let bonds = bonds(&character, Some(&user), birthdays::today()?).await?;

    Ok(Json(json!({
        "character": CharacterDetail::from(&character),
        "appearances": appearances.iter().map(SeriesCard::from).collect::<Vec<_>>(),
        "costars": costars,
        "bonds": bonds,
    })))
}
