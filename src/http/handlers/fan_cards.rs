use laravel::inertia::{self, Page, props};

use crate::actions::fan_cards::card;
use crate::models::{Standing, User};

pub async fn show(user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    Ok(inertia::render("Profiles/Card", props! { card => card(&user).await? }))
}
