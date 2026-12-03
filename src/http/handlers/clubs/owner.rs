use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::clubs;
use crate::http::handlers::clubs::moderating;
use crate::models::{Club, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Handover {
    /// The member who becomes the owner.
    #[validate(required, min_value(1))]
    user: i64,
}

/// The owner handing the club to another member. They stay on as a moderator.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<Handover>,
) -> laravel::Result<Redirect> {
    if !moderating(&club, &user).await?.owns() {
        return Err(laravel::abort(403));
    }
    match clubs::transfer(&club, form.user, None).await? {
        true => Ok(Redirect::to(format!("/clubs/{}", club.slug)).with("status", "The club has a new owner.")),
        false => Err(laravel::abort(404)),
    }
}
