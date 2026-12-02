use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::settings::profile::{self, ProfileForm};
use crate::models::User;

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    profile::save(&mut user, form).await?;

    Ok(Redirect::back())
}
