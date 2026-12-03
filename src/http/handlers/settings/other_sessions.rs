use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::accounts::ConfirmPassword;
use crate::actions::browser_sessions;
use crate::models::User;

/// Signs out every other browser.
pub async fn destroy(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    browser_sessions::sign_out_other_browsers(&auth, &session, &form.password).await?;

    Ok(Redirect::back().with("status", "Signed out of every other browser."))
}
