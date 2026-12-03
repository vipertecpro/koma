use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::blocks;
use crate::actions::fan_cards::card;
use crate::models::{Standing, User};

/// `GET /users/{handle}/card`: another fan's card, as `/@handle/card` shows it. A block either way
/// answers 404, as the profile does.
pub async fn show(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    blocks::refuse_if_hidden(Some(&me), &user).await?;

    Ok(Json(json!({ "card": card(&user).await? })))
}
