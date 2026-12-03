use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::verification::{self, Verified};
use crate::http::handlers::{onboarding, settings};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Code {
    #[validate(required, min_length(6), max_length(12))]
    pub code: String,
}

/// The code page for a signed-in fan: proving a new address from Settings, or (for an account
/// from before codes came first) the account's own.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.email_verified_at.is_some() && user.pending_email.is_none() {
        return Ok(redirect!(onboarding::show).into_response());
    }

    Ok(inertia::render(
        "auth/Verify",
        props! { email => verification::address(&user).to_owned() },
    )
    .into_response())
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Code>,
) -> laravel::Result<Redirect> {
    let changing = user.pending_email.is_some();

    match verification::confirm(&mut user, &form.code).await? {
        Verified::Done if changing => {
            Ok(redirect!(settings::account::edit).with("status", format!("Your email is now {}.", user.email)))
        }
        Verified::Done => Ok(Redirect::intended(onboarding::show, ())),
        Verified::Wrong => {
            invalid!(code => "That code is wrong or has expired. Send a new one and try again.")
        }
        Verified::Taken => {
            invalid!(code => "That address now belongs to another account. Choose another one.")
        }
    }
}
