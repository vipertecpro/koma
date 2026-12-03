use laravel::auth::Passwords;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::accounts::{self, ResetPassword};
use crate::http::handlers::auth::sessions;
use crate::models::User;

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn create(Params(token): Params<String>, Query(link): Query<ResetLink>) -> Page {
    inertia::render("auth/Reset", props! { token, email => link.email })
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    accounts::reset_password(&passwords, &form).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been reset. Log in with the new one."))
}
