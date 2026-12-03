use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::verification;
use crate::models::User;

/// Sends a fresh code to the address waiting to be proved. The route is throttled and the action
/// capped per account per day, so nobody can flood an inbox.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.email_verified_at.is_none() || user.pending_email.is_some() {
        verification::send_code(&user).await?;
    }

    Ok(Redirect::back().with("status", "We sent a new code. It works for 15 minutes."))
}
