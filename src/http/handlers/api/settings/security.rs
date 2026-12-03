use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::two_factor::{self, Starter};
use crate::actions::{browser_sessions, tokens};
use crate::models::User;

/// `GET /me/security`: whether two-step sign-in is on, how many recovery codes are left (never
/// the codes), whether a setup this phone started is waiting for its first code, the phones and
/// the browsers.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let current = tokens::current(&request).await?.map(|token| token.id);

    Ok(Json(json!({
        "two_factor": user.has_two_factor(),
        "recovery_codes_left": two_factor::recovery_codes_left(&user),
        "setup_pending": match current {
            Some(token) => two_factor::pending_secret(&user, Starter::Token(token)).await?.is_some(),
            None => false,
        },
        "devices": tokens::devices(user.id, current).await?,
        "browsers": browser_sessions::list(user.id, None).await?,
    })))
}
