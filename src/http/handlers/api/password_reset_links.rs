use laravel::auth::Passwords;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::accounts::{ForgotPassword, RESET_LINK_SENT};
use crate::models::User;

/// `POST /password-reset-links`: emails the same reset link as `/forgot`. The answer is identical
/// whether or not the address has an account, and the email is queued, so neither the words nor
/// the time taken say which. The link opens `/reset/{token}`; the app can claim that path as a
/// universal link and finish with `POST /password-resets`.
pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Response> {
    passwords.send_reset_link(&form.email).await?;

    Ok(Json(json!({ "message": RESET_LINK_SENT }))
        .with_status(StatusCode::ACCEPTED)
        .into_response())
}
