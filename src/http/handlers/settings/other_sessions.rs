use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    password: Password,
}

/// Signs out every other browser. Re-storing the password changes the fingerprint other
/// sessions carry, and deleting their rows makes the change immediate.
pub async fn destroy(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    if let Some(user_id) = auth.id().await? {
        let current = session.id();
        let user_id = user_id.to_string().parse::<i64>().unwrap_or_default();

        db::query!("DELETE FROM sessions WHERE user_id = {user_id} AND id <> {current}")
            .delete()
            .await?;
    }

    Ok(Redirect::back().with("status", "Signed out of every other browser."))
}
