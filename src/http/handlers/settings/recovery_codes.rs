use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::two_factor;
use crate::models::User;

/// Replaces every recovery code, so a printed list that went missing stops working.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    if let Some(codes) = two_factor::replace_recovery_codes(&mut user).await? {
        session.flash("two_factor.recovery_codes", codes);
    }

    Ok(Redirect::back())
}
