use laravel::auth::{Auth, Authenticated};
use laravel::prelude::*;

use crate::actions::accounts::{self, ChangeEmail};
use crate::actions::{browser_sessions, tokens};
use crate::http::handlers::auth::email_verification;
use crate::models::User;

/// A new address waits until its code comes back. Asking signs out every other browser and
/// every phone, then shows the code page.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<ChangeEmail>,
) -> laravel::Result<Redirect> {
    if !accounts::change_email(&mut user, &form.email).await? {
        return Ok(Redirect::back());
    }

    browser_sessions::sign_out_other_browsers(&auth, &session, &form.password).await?;
    tokens::revoke_all(user.id).await?;

    Ok(redirect!(email_verification::show))
}
