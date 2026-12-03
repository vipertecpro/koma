use laravel::inertia::{self, Page, props};

use crate::actions::watchlist;
use crate::http::resources::Profile;
use crate::models::{Standing, User};

/// `/@handle/watchlist`, grouped by status in the page.
pub async fn show(user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    // track B: block filter goes here (a fan who blocked the reader answers 404), the same as
    // `GET /api/v1/users/{handle}/watchlist`

    let (lines, _) = watchlist::lines(user.id, None, 300).await?;

    Ok(inertia::render(
        "Profiles/Watchlist",
        props! { profile => Profile::from(&user), lines },
    ))
}
