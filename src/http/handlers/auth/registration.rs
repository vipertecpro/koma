use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::actions::verification;
use crate::http::handlers::auth::email_verification;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(60))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, regex(r"\A[a-z0-9_.]{3,30}\z"), unique(User::handle))]
    handle: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/Join", props! {})
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<SignUp>) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: form.name.trim(),
        handle: &form.handle,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;
    verification::send_code(&user).await?;

    Ok(redirect!(email_verification::show))
}
