use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::clubs;
use crate::http::handlers::clubs::moderating;
use crate::models::{Club, User};

/// A moderator letting someone in. The fan is named by id inside this club's requests only, so
/// no other club's requests can be reached through it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    moderating(&club, &user).await?;
    match clubs::approve(&club, fan_id).await? {
        true => Ok(Redirect::back().with("status", "Let in.")),
        false => Err(laravel::abort(404)),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    moderating(&club, &user).await?;
    match clubs::decline(&club, fan_id).await? {
        true => Ok(Redirect::back().with("status", "Request declined.")),
        false => Err(laravel::abort(404)),
    }
}
