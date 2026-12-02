use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::two_factor;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(required, max_length(10))]
    code: String,
}

/// Turns two-step sign-in on once the app shows the right code, and shows recovery codes once.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let Some(secret) = session.get::<String>("two_factor.setup_secret") else {
        return Ok(Redirect::back());
    };

    if !two_factor::verify(&secret, &user.email, &form.code) {
        invalid!(code => "That code didn't match. Codes change every 30 seconds; try the current one.");
    }

    let codes = two_factor::recovery_codes();

    update!(user {
        two_factor_secret: &secret,
        two_factor_recovery_codes: serde_json::to_string(&codes)?,
        two_factor_confirmed_at: laravel::now(),
    })
    .await?;

    session.forget("two_factor.setup_secret");
    session.flash("two_factor.recovery_codes", codes);

    Ok(Redirect::back().with("status", "Two-step sign-in is on."))
}
