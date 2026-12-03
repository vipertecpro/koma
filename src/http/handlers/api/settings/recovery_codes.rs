use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::two_factor;
use crate::models::User;

/// `POST /me/recovery-codes`: needs the current password. Replaces every recovery code and shows
/// the new ones this once.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Json<serde_json::Value>> {
    match two_factor::replace_recovery_codes(&mut user).await? {
        Some(codes) => Ok(Json(json!({ "recovery_codes": codes }))),
        None => Err(laravel::abort(409)),
    }
}
