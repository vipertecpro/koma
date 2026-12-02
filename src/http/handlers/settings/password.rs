use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ChangePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// Changing the password signs every other device out, including any attacker's, and every phone.
pub async fn update(auth: Auth<User>, Valid(form): Valid<ChangePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    if let Some(user) = auth.user().await? {
        tokens::revoke_all(user.id).await?;
    }

    Ok(Redirect::back().with("status", "Password changed. Your other devices are signed out."))
}
