use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::User;

/// `DELETE /me/devices/{id}`: signs one of the fan's phones out, this one included. Another fan's
/// device id is a 404, the same as one that doesn't exist.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    match tokens::revoke_device(user.id, id).await? {
        true => Ok(StatusCode::NO_CONTENT.into_response()),
        false => Err(laravel::abort(404)),
    }
}
