use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::two_factor::{self, Confirmation, Starter};
use crate::http::handlers::api::settings::token_id;
use crate::http::handlers::settings::two_factor_confirmations::Code;
use crate::models::User;

/// `POST /me/two-factor/confirmation`: turns two-step sign-in on once the authenticator app shows
/// the right code, and returns the eight recovery codes. This is the only time they're shown. Only
/// the token that started setup can confirm it; any other gets `409`, as with no setup at all.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    form: ValidRequest<Code>,
) -> laravel::Result<Json<serde_json::Value>> {
    let token = token_id(form.request()).await?;
    match two_factor::confirm_setup(&mut user, Starter::Token(token), &form.code).await? {
        Confirmation::On(codes) => Ok(Json(json!({ "recovery_codes": codes }))),
        Confirmation::WrongCode => {
            invalid!(code => "That code didn't match. Codes change every 30 seconds; try the current one.")
        }
        Confirmation::NoSetup => Err(laravel::abort(409)),
    }
}
