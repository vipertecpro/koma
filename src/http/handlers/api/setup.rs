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
    /// `verify`, then `welcome`, then `done`. Only a `done` account gets a full token.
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

/// `GET /me/setup`: what a setup token may ask. The address the code went to is the fan's own.
pub async fn show(Authenticated(user): Authenticated<User>) -> Json<serde_json::Value> {
    Json(json!({
        "setup": Setup::from(&user),
        "email": user.email,
        "genres": GENRES,
    }))
}
