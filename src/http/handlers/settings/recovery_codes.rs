use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;

use crate::actions::two_factor;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    password: Password,
}

/// Replaces every recovery code, so a printed list that went missing stops working.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    if !user.has_two_factor() {
        return Ok(Redirect::back());
    }

    let codes = two_factor::recovery_codes();
    update!(user {
        two_factor_recovery_codes: serde_json::to_string(&codes)?
    })
    .await?;
    session.flash("two_factor.recovery_codes", codes);

    Ok(Redirect::back())
}
