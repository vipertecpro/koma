use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::two_factor::{self, Starter};
use crate::http::handlers::api::settings::token_id;
use crate::models::User;

/// `POST /me/two-factor`: needs the current password. Returns a new secret, as text, as the
/// `otpauth://` link an authenticator app opens and as a QR code. It's shown only here, while it
/// waits for its first code; nothing returns it again. Only this phone's token can confirm it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<ConfirmPassword>,
) -> laravel::Result<Response> {
    let token = token_id(input.request()).await?;
    let Some(secret) = two_factor::begin_setup(&user, Starter::Token(token)).await? else {
        return Err(laravel::abort(409));
    };
    let url = two_factor::setup_url(&secret, &user.email)?;

    Ok(Json(json!({
        "secret": secret,
        "otpauth_url": url,
        "qr_svg": two_factor::qr_svg(&url)?,
    }))
    .with_status(StatusCode::CREATED)
    .into_response())
}

/// `DELETE /me/two-factor`: needs the current password.
pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Response> {
    two_factor::turn_off(&mut user).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}
