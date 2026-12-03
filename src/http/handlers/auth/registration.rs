use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::accounts::{self, CODE_SENT, SignUp};
use crate::actions::sign_in::refuse_if_blocked;
use crate::http::handlers::onboarding;
use crate::models::User;

/// The address someone just joined with, kept in their session until its code comes back.
const JOINING: &str = "joining.email";

/// The code, from someone not signed in yet.
#[laravel::input]
#[validate(anyone)]
pub struct JoiningCode {
    #[validate(required, min_length(6), max_length(12))]
    pub code: String,
}

pub async fn create() -> Page {
    inertia::render("auth/Join", props! {})
}

/// Joins, or emails the address's owner when it already has an account; either way the next
/// page asks for the code, so the form can't be used to learn which addresses are on Koma.
/// Nobody is signed in until the code comes back.
pub async fn store(session: Session, Valid(form): Valid<SignUp>) -> laravel::Result<Redirect> {
    accounts::join(&form).await?;
    session.put(JOINING, &form.email);

    Ok(redirect!(verify_show))
}

/// `GET /join/verify`: the code page for someone who has just joined.
pub async fn verify_show(session: Session) -> laravel::Result<Response> {
    let Some(email) = session.get::<String>(JOINING) else {
        return Ok(redirect!(create).into_response());
    };

    Ok(inertia::render(
        "auth/Verify",
        props! {
            email => email,
            action => "/join/verify",
            resend => "/join/verify/resend",
            joining => true,
        },
    )
    .into_response())
}

/// `POST /join/verify`: a right code verifies the account and signs it in.
pub async fn verify_store(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<JoiningCode>,
) -> laravel::Result<Redirect> {
    let email = session.get::<String>(JOINING).unwrap_or_default();
    let Some(user) = accounts::finish_joining(&email, &form.code).await? else {
        invalid!(code => "That code is wrong or has expired. Send a new one and try again.");
    };
    refuse_if_blocked(&user)?;

    session.forget(JOINING);
    auth.login(&user).await?;

    Ok(redirect!(onboarding::show))
}

/// `POST /join/verify/resend`: the same answer whether or not a code went out.
pub async fn verify_resend(session: Session) -> laravel::Result<Redirect> {
    if let Some(email) = session.get::<String>(JOINING) {
        accounts::resend_joining_code(&email).await?;
    }

    Ok(Redirect::back().with("status", CODE_SENT))
}
