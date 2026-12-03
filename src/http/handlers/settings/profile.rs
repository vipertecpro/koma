use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::profiles::{ProfileForm, save};
use crate::http::resources::Profile;
use crate::models::User;

pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render("Settings/Profile", props! { profile => Profile::from(&user) })
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    save(&mut user, form).await?;

    Ok(Redirect::back().with("status", "Profile saved."))
}
