use laravel::auth::Passwords;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::accounts::{ForgotPassword, RESET_LINK_SENT};
use crate::models::User;

pub async fn create() -> Page {
    inertia::render("auth/Forgot", props! {})
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(Redirect::back().with("status", RESET_LINK_SENT))
}
