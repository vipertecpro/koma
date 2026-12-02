use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::auth::two_factor_challenge;
use crate::http::handlers::home;
use crate::models::{Standing, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn store(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    rate_limit::clear(&key).await?;
    refuse_if_blocked(&user)?;

    if user.has_two_factor() {
        session.put("login.pending_user", user.id);
        session.put("login.remember", login.remember);

        return Ok(redirect!(two_factor_challenge::create));
    }

    auth.login(&user).remember(login.remember).await?;

    Ok(Redirect::intended(home::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}

/// Banned and suspended people can't sign in; the message says which, and until when.
pub fn refuse_if_blocked(user: &User) -> laravel::Result<()> {
    match user.standing() {
        Standing::Active => Ok(()),
        Standing::Banned => invalid!(email => "This account has been banned for breaking the community guidelines."),
        Standing::Suspended => {
            let until = user
                .suspended_until
                .map(|until| until.strftime("%-d %B %Y").to_string())
                .unwrap_or_default();

            invalid!(email => format!("This account is suspended until {until}."))
        }
    }
}
