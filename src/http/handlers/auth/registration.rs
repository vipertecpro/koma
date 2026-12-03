use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::accounts::{self, SignUp};
use crate::http::handlers::auth::email_verification;
use crate::models::User;

pub async fn create() -> Page {
    inertia::render("auth/Join", props! {})
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<SignUp>) -> laravel::Result<Redirect> {
    let user = accounts::register(&form).await?;
    auth.login(&user).await?;

    Ok(redirect!(email_verification::show))
}
