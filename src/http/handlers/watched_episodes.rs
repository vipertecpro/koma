use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::watchlist;
use crate::models::{Series, User};

/// "I've watched it": moves the fan's progress up to this episode, which lifts the spoiler shield.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Params((_, number)): Params<(String, i32)>,
) -> laravel::Result<Redirect> {
    if number < 1 || number > series.episodes_count {
        return Err(laravel::abort(404));
    }

    watchlist::mark_watched(&user, &series, number).await?;

    Ok(Redirect::back())
}
