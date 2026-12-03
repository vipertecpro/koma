use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::User;

/// Revokes one mobile app sign-in.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    tokens::revoke_device(user.id, id).await?;

    Ok(Redirect::back().with("status", "That device is signed out."))
}
