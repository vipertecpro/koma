use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;

use crate::models::User;

/// Revokes one mobile app sign-in.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let user_id = user.id;

    db::query!("DELETE FROM api_tokens WHERE id = {id} AND user_id = {user_id}")
        .delete()
        .await?;

    Ok(Redirect::back().with("status", "That device is signed out."))
}
