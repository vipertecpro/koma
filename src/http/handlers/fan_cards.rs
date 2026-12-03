use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::actions::blocks;
use crate::actions::fan_cards::card;
use crate::models::{Standing, User};

pub async fn show(auth: Auth<User>, user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    blocks::refuse_if_hidden(auth.user().await?.as_ref(), &user).await?;

    Ok(inertia::render("Profiles/Card", props! { card => card(&user).await? }))
}
