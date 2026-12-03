use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::verification;
use crate::http::handlers::onboarding;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Code {
    #[validate(required, min_length(6), max_length(12))]
    pub code: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.email_verified_at.is_some() {
        return Ok(redirect!(onboarding::show).into_response());
    }

    Ok(inertia::render("auth/Verify", props! { email => user.email.clone() }).into_response())
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Code>,
) -> laravel::Result<Redirect> {
    if !verification::confirm(&mut user, &form.code).await? {
        invalid!(code => "That code is wrong or has expired. Send a new one and try again.");
    }

    Ok(Redirect::intended(onboarding::show, ()))
}
