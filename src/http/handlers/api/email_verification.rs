use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::{tokens, verification};
use crate::http::handlers::api::setup::Setup;
use crate::http::handlers::auth::email_verification::Code;
use crate::models::User;

/// `POST /me/verification`: checks the emailed code, as `/verify` does. When that finishes
/// setting the account up (a fan re-verifying a changed address), a setup token is traded for a
/// full one, returned as `token`.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    form: ValidRequest<Code>,
) -> laravel::Result<Json<serde_json::Value>> {
    if user.email_verified_at.is_none() && !verification::confirm(&mut user, &form.code).await? {
        invalid!(code => "That code is wrong or has expired. Send a new one and try again.");
    }

    Ok(Json(json!({
        "setup": Setup::from(&user),
        "token": tokens::upgrade(form.request(), &user).await?,
    })))
}
