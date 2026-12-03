use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::previews::{self, CharacterPreview, SeriesPreview};
use crate::models::{Character, Series, User};

/// `GET /api/v1/series/{slug}/preview`: what a long press on a series shows.
pub async fn series(Authenticated(fan): Authenticated<User>, series: Series) -> laravel::Result<Json<SeriesPreview>> {
    Ok(Json(previews::series(&series, Some(&fan)).await?))
}

/// `GET /api/v1/characters/{slug}/preview`: what a long press on a character shows.
pub async fn character(
    Authenticated(fan): Authenticated<User>,
    character: Character,
) -> laravel::Result<Json<CharacterPreview>> {
    Ok(Json(previews::character(&character, Some(&fan)).await?))
}
