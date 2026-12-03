use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::accounts::{self, ChangeEmail};
use crate::http::handlers::auth::email_verification;
use crate::models::User;

/// A new address has to be verified again before it counts.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ChangeEmail>,
) -> laravel::Result<Redirect> {
    if !accounts::change_email(&mut user, &form.email).await? {
        return Ok(Redirect::back());
    }

    Ok(redirect!(email_verification::show))
}
