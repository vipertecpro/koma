use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::verification;
use crate::models::User;

/// `POST /me/verification/resend`: a fresh code for the address waiting to be proved, replacing
/// the last one. Throttled with the website's bucket, and capped per account per day.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.email_verified_at.is_none() || user.pending_email.is_some() {
        verification::send_code(&user).await?;
    }

    Ok(
        Json(json!({ "message": "We sent a new code. It works for 15 minutes." }))
            .with_status(StatusCode::ACCEPTED)
            .into_response(),
    )
}
