use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::clubs::{self, Joined};
use crate::http::handlers::clubs::standing_in;
use crate::models::{Club, User};

#[laravel::input]
#[validate(authenticated)]
pub struct JoinForm {
    /// A note to the moderators of a private club.
    #[validate(max_length(600))]
    message: Option<String>,
}

/// Joins a public club, or asks to join a private one.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<JoinForm>,
) -> laravel::Result<Redirect> {
    standing_in(&club, &user).await?;
    let status = match clubs::join(&club, &user, form.message.as_deref().unwrap_or_default()).await? {
        Joined::Member => "You're in.",
        Joined::Requested => "Asked. A moderator will let you in.",
        Joined::Already => "You're already in, or waiting to be let in.",
    };

    Ok(Redirect::back().with("status", status))
}

/// Leaves a club, or withdraws a request to join.
pub async fn destroy(Authenticated(user): Authenticated<User>, club: Club) -> laravel::Result<Redirect> {
    standing_in(&club, &user).await?;
    clubs::leave(&club, &user).await?;

    Ok(Redirect::back().with("status", "You've left the club."))
}
