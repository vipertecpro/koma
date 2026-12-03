use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::two_factor::{self, Starter};
use crate::models::User;

/// Starts setup: a new secret waits until the person proves their app has it. Only this browser
/// session sees it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    two_factor::begin_setup(&user, Starter::Session(&session.id())).await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    two_factor::turn_off(&mut user).await?;

    Ok(Redirect::back().with("status", "Two-step sign-in is off."))
}
