use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::clubs::{self, Role};
use crate::http::handlers::clubs::moderating;
use crate::models::{Club, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RoleForm {
    #[validate(required, one_of("moderator", "member"))]
    role: String,
}

/// The owner making a member a moderator, or a moderator a member again.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Redirect> {
    let standing = moderating(&club, &user).await?;
    let role = Role::parse(&form.role).ok_or_else(|| laravel::abort(422))?;
    match clubs::set_role(&club, &standing, fan_id, role).await? {
        true => Ok(Redirect::back().with("status", "Role changed.")),
        false => Err(laravel::abort(404)),
    }
}

/// Removing someone from the club.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    let standing = moderating(&club, &user).await?;
    match clubs::expel(&club, &standing, user.id, fan_id).await? {
        true => Ok(Redirect::back().with("status", "Removed from the club.")),
        false => Err(laravel::abort(404)),
    }
}
