use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::accounts::{self, ChangePassword};
use crate::actions::tokens;
use crate::models::User;

/// `PUT /me/password`: needs the current password. Every browser and every phone is signed out,
/// any attacker's included; this phone gets a fresh token in the answer and must swap it in.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<ChangePassword>,
) -> laravel::Result<Json<serde_json::Value>> {
    let device = tokens::current(input.request())
        .await?
        .map_or_else(|| "Koma app".to_owned(), |token| token.name);

    accounts::store_password(&mut user, &input.password).await?;
    let token = tokens::issue(&user, &device).await?;

    Ok(Json(json!({ "token": token })))
}
