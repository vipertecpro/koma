pub mod interests;
pub mod profile;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::http::resources::Profile;
use crate::models::User;
use crate::support::genres::GENRES;

/// The two steps after sign-up: a photo and bio, then interests.
pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Welcome",
        props! {
            profile => Profile::from(&user),
            genres => GENRES,
        },
    )
}
