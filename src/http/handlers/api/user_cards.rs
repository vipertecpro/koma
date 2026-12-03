use laravel::prelude::*;
use serde_json::json;

use crate::actions::fan_cards::card;
use crate::models::{Standing, User};

/// `GET /users/{handle}/card`: another fan's card, as `/@handle/card` shows it.
pub async fn show(user: User) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    // track B: block filter goes here (a fan who blocked the reader answers 404)

    Ok(Json(json!({ "card": card(&user).await? })))
}
