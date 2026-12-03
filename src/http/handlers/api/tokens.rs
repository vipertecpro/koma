use std::sync::OnceLock;

use laravel::hash::{self, Password, PasswordHash};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::sign_in::refuse_if_blocked;
use crate::actions::{tokens, two_factor};
use crate::http::handlers::api::setup::Setup;
use crate::http::resources::Me;
use crate::models::User;
use crate::support::permission;

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[validate(required, max_length(100))]
    device_name: String,
    /// The authenticator code, when the account has two-step sign-in on.
    code: Option<String>,
}

/// Signs the mobile app in and returns a token it keeps in the phone's secure storage.
pub async fn store(form: ValidRequest<SignIn>) -> laravel::Result<Json<serde_json::Value>> {
    let limit = Limit::per_minute(5);
    let key = format!("api-login:{}|{}", form.email, form.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = check_credentials(&form.email, &form.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    refuse_if_blocked(&user)?;

    if user.has_two_factor() {
        let (account_key, account_limit) = (two_factor::limit_key(user.id), two_factor::limit());
        rate_limit::check(&account_key, account_limit).await??;
        let passed = match &form.code {
            Some(code) => two_factor::accept(&user, code).await?,
            None => false,
        };

        if !passed {
            rate_limit::hit(&key, limit).await?;
            if form.code.is_some() {
                rate_limit::hit(&account_key, account_limit).await?;
            }
            invalid!(code => "Enter the code from your authenticator app.");
        }
        rate_limit::clear(&account_key).await?;
    }

    rate_limit::clear(&key).await?;
    // Verifying an email is what makes an account cost something, so the app can't skip it: an
    // account that isn't set up gets a `setup` token, which opens only the verify and welcome
    // endpoints (`actions::tokens`).
    let token = tokens::issue(&user, &form.device_name).await?;
    let is_staff = !permission::of(user.id).await?.is_empty();

    Ok(Json(json!({
        "token": token,
        "user": Me::new(&user, is_staff),
        "setup": Setup::from(&user),
    })))
}

/// Signs this device out by revoking the token it used.
pub async fn destroy(request: Request) -> laravel::Result<Response> {
    if let Some(token) = request.bearer_token() {
        tokens::revoke(token).await?;
    }

    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The API has no session, so it checks the password itself. When no account matches it still
/// checks a throwaway hash, so the response time doesn't reveal which emails have accounts.
async fn check_credentials(email: &str, password: &Password) -> laravel::Result<Option<User>> {
    static DECOY: OnceLock<PasswordHash> = OnceLock::new();

    let user = User::first_where(User::email.eq(email)).await?;
    let stored = match &user {
        Some(user) => user.password.clone(),
        None => match DECOY.get() {
            Some(decoy) => decoy.clone(),
            None => {
                let decoy = hash::make("a password no account has").await?;
                DECOY.get_or_init(|| decoy).clone()
            }
        },
    };

    Ok(match hash::check(password, &stored).await {
        true => user,
        false => None,
    })
}
