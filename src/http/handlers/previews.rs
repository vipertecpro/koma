use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::previews::{self, CharacterPreview, SeriesPreview};
use crate::models::{Character, Series, User};

/// The card that opens over a series link.
pub async fn series(auth: Auth<User>, series: Series) -> laravel::Result<Json<SeriesPreview>> {
    let viewer = auth.user().await?;
    Ok(Json(previews::series(&series, viewer.as_ref()).await?))
}

/// The card that opens over a character link.
pub async fn character(auth: Auth<User>, character: Character) -> laravel::Result<Json<CharacterPreview>> {
    let viewer = auth.user().await?;
    Ok(Json(previews::character(&character, viewer.as_ref()).await?))
}
