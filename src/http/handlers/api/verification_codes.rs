use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::verification;
use crate::models::User;

/// `POST /me/verification/resend`: a fresh code, replacing the last one. Throttled with the
/// website's bucket, so nobody can flood an inbox from either side.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.email_verified_at.is_none() {
        verification::send_code(&user).await?;
    }

    Ok(
        Json(json!({ "message": "We sent a new code. It works for 15 minutes." }))
            .with_status(StatusCode::ACCEPTED)
            .into_response(),
    )
}
