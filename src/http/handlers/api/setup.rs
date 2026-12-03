use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::models::User;
use crate::support::genres::GENRES;

/// Where an account stands on the way to being set up, and the step the app shows next.
#[derive(Clone, Debug, Serialize)]
pub struct Setup {
    pub verified_email: bool,
    pub onboarded: bool,
    /// `welcome`, then `done`. Only a `done` account gets a full token. (`verify` is kept for
    /// accounts from before a code came before the first token.)
    pub step: &'static str,
}

impl From<&User> for Setup {
    fn from(user: &User) -> Self {
        Setup {
            verified_email: user.email_verified_at.is_some(),
            onboarded: user.onboarded_at.is_some(),
            step: match (user.email_verified_at.is_some(), user.onboarded_at.is_some()) {
                (false, _) => "verify",
                (true, false) => "welcome",
                (true, true) => "done",
            },
        }
    }
}

/// `GET /me/setup`: what a setup token may ask. Both addresses are the fan's own: `email`, and
/// `pending_email` while a change waits for its code.
pub async fn show(Authenticated(user): Authenticated<User>) -> Json<serde_json::Value> {
    Json(json!({
        "setup": Setup::from(&user),
        "email": user.email,
        "pending_email": user.pending_email,
        "genres": GENRES,
    }))
}
