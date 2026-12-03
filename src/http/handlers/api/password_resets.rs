use laravel::auth::Passwords;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::accounts::{self, ResetPassword};
use crate::models::User;

/// `POST /password-resets`: sets a new password with the token from the emailed link, as `/reset`
/// does. Every browser and every phone is signed out; the app then signs in with the new password.
pub async fn store(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPassword>,
) -> laravel::Result<Json<serde_json::Value>> {
    accounts::reset_password(&passwords, &form).await?;

    Ok(Json(
        json!({ "message": "Your password has been reset. Sign in with the new one." }),
    ))
}
