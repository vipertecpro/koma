use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::accounts::ChangePassword;
use crate::actions::tokens;
use crate::models::User;

/// Changing the password signs every other device out, including any attacker's, and every phone.
pub async fn update(auth: Auth<User>, Valid(form): Valid<ChangePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    if let Some(user) = auth.user().await? {
        tokens::revoke_all(user.id).await?;
    }

    Ok(Redirect::back().with("status", "Password changed. Your other devices are signed out."))
}
