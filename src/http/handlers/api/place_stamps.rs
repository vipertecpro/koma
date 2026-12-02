use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::pilgrimage;
use crate::models::{Place, User};

/// Stamps a place in the fan's pilgrimage book. The app only offers it once the phone says the
/// fan is there; the request carries no location, so Koma never learns where anyone is.
pub async fn store(Authenticated(user): Authenticated<User>, place: Place) -> laravel::Result<Json<serde_json::Value>> {
    pilgrimage::stamp(&user, &place).await?;

    answer(&place, true).await
}

/// Takes the stamp back out of the fan's book: a keepsake the fan no longer wants to keep.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    place: Place,
) -> laravel::Result<Json<serde_json::Value>> {
    pilgrimage::unstamp(&user, &place).await?;

    answer(&place, false).await
}

async fn answer(place: &Place, stamped: bool) -> laravel::Result<Json<serde_json::Value>> {
    let place_id = place.id;
    let stamps_count = laravel::db::query!("SELECT stamps_count FROM places WHERE id = {place_id}")
        .scalar::<i32>()
        .await?
        .unwrap_or(0);

    Ok(Json(json!({ "stamped": stamped, "stamps_count": stamps_count })))
}
