use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::two_factor::{self, Confirmation, Starter};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Code {
    #[validate(required, max_length(10))]
    pub code: String,
}

/// Turns two-step sign-in on once the app shows the right code, and shows recovery codes once.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Code>,
) -> laravel::Result<Redirect> {
    match two_factor::confirm_setup(&mut user, Starter::Session(&session.id()), &form.code).await? {
        Confirmation::On(codes) => {
            session.flash("two_factor.recovery_codes", codes);

            Ok(Redirect::back().with("status", "Two-step sign-in is on."))
        }
        Confirmation::WrongCode => {
            invalid!(code => "That code didn't match. Codes change every 30 seconds; try the current one.")
        }
        Confirmation::NoSetup => Ok(Redirect::back()),
    }
}
