use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::tokens;
use crate::actions::verification::{self, Verified};
use crate::http::handlers::api::setup::Setup;
use crate::http::handlers::auth::email_verification::Code;
use crate::models::User;

/// `POST /me/verification`: checks the code sent to a new address (`PUT /me/email`), or to an
/// account's own address from before codes came before tokens. When the account is set up and
/// this phone holds a `setup` token, the answer trades it for a full one, as `token`.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    form: ValidRequest<Code>,
) -> laravel::Result<Json<serde_json::Value>> {
    if user.email_verified_at.is_none() || user.pending_email.is_some() {
        match verification::confirm(&mut user, &form.code).await? {
            Verified::Done => {}
            Verified::Wrong => {
                invalid!(code => "That code is wrong or has expired. Send a new one and try again.")
            }
            Verified::Taken => {
                invalid!(code => "That address now belongs to another account. Choose another one.")
            }
        }
    }

    Ok(Json(json!({
        "setup": Setup::from(&user),
        "email": user.email,
        "token": tokens::upgrade(form.request(), &user).await?,
    })))
}
