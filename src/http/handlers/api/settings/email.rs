use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::accounts::{self, ChangeEmail};
use crate::actions::{browser_sessions, tokens};
use crate::http::handlers::api::setup::Setup;
use crate::models::User;

/// `PUT /me/email`: needs the current password. The new address waits as `pending_email` until
/// its code comes back through `POST /me/verification`; the account stays signed in and set up on
/// the old one meanwhile. Every browser and every other phone is signed out. The answer is the
/// same whether or not the new address already has an account.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<ChangeEmail>,
) -> laravel::Result<Json<serde_json::Value>> {
    if accounts::change_email(&mut user, &input.email).await? {
        let current = tokens::current(input.request()).await?.map(|token| token.id);
        browser_sessions::sign_out_all(&mut user, &input.password).await?;
        tokens::revoke_others(user.id, current).await?;
    }

    Ok(Json(json!({
        "email": user.email,
        "pending_email": user.pending_email,
        "setup": Setup::from(&user),
    })))
}
