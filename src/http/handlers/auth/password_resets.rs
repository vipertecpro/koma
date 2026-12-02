use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::tokens;
use crate::http::handlers::auth::sessions;
use crate::models::User;

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::auth::page(reset_password)]
pub async fn create(Params(token): Params<String>, Query(link): Query<ResetLink>) -> Page {
    inertia::render("auth/Reset", props! { token, email => link.email })
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;
    // Whoever had the old password may have signed a phone in with it.
    if let Some(user) = User::first_where(User::email.eq(&form.email)).await? {
        tokens::revoke_all(user.id).await?;
    }

    Ok(redirect!(sessions::create).with("status", "Your password has been reset. Log in with the new one."))
}
