use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::characters::{appearances, cast};
use crate::http::resources::{CharacterDetail, SeriesCard};
use crate::models::Character;

pub async fn show(character: Character) -> laravel::Result<Json<serde_json::Value>> {
    let appearances = appearances(character.id).await?;
    let costars = match appearances.first() {
        Some(main) => cast(main.id, 12)
            .await?
            .into_iter()
            .filter(|other| other.slug != character.slug)
            .collect(),
        None => Vec::new(),
    };

    Ok(Json(json!({
        "character": CharacterDetail::from(&character),
        "appearances": appearances.iter().map(SeriesCard::from).collect::<Vec<_>>(),
        "costars": costars,
    })))
}
