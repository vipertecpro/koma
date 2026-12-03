use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::browser_sessions;
use crate::models::User;

/// `DELETE /me/browser-sessions`: needs the current password. Signs out every browser; the phones
/// stay signed in.
pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ConfirmPassword>,
) -> laravel::Result<Response> {
    browser_sessions::sign_out_all(&mut user, &form.password).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}
