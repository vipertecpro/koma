//! Track C (community): the club pages, their management and the picture address for posts in
//! private clubs. Who may see what is decided in `actions::clubs`.

pub mod browse;
pub mod manage;
pub mod members;
pub mod memberships;
pub mod notices;
pub mod owner;
pub mod pictures;
pub mod requests;
pub mod show;

use crate::actions::clubs::{self, Standing};
use crate::models::{Club, User};

/// The signed-in fan's standing in a club they may see, or not found: a suspended club is gone.
pub(crate) async fn standing_in(club: &Club, user: &User) -> laravel::Result<Standing> {
    if !clubs::is_visible(club) {
        return Err(laravel::abort(404));
    }
    clubs::standing(club.id, Some(user.id)).await
}

/// The fan's standing, if they moderate this club. Anyone else gets not found, so the manage
/// pages of a private club don't confirm it has any.
pub(crate) async fn moderating(club: &Club, user: &User) -> laravel::Result<Standing> {
    let standing = standing_in(club, user).await?;
    match standing.moderates() {
        true => Ok(standing),
        false => Err(laravel::abort(404)),
    }
}
