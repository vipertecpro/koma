use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::actions::{blocks, watchlist};
use crate::http::resources::Profile;
use crate::models::{Standing, User};

/// `/@handle/watchlist`, grouped by status in the page.
pub async fn show(auth: Auth<User>, user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    blocks::refuse_if_hidden(auth.user().await?.as_ref(), &user).await?;

    let (lines, _) = watchlist::lines(user.id, None, 300).await?;

    Ok(inertia::render(
        "Profiles/Watchlist",
        props! { profile => Profile::from(&user), lines },
    ))
}
