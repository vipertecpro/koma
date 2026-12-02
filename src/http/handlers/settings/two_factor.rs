use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::two_factor;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    password: Password,
}

/// Starts setup: a new secret waits in the session until the person proves their app has it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    if !user.has_two_factor() {
        session.put("two_factor.setup_secret", two_factor::new_secret());
    }

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;

    Ok(Redirect::back().with("status", "Two-step sign-in is off."))
}
