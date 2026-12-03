use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit;
use laravel::validation::invalid;

use crate::actions::{sign_in, two_factor};
use crate::http::handlers::auth::sessions;
use crate::http::handlers::home;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    code: Option<String>,
    recovery_code: Option<String>,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if session.get::<i64>("login.pending_user").is_none() {
        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(inertia::render("auth/TwoStep", props! {}).into_response())
}

pub async fn store(auth: Auth<User>, session: Session, Valid(form): Valid<Challenge>) -> laravel::Result<Redirect> {
    let Some(user_id) = session.get::<i64>("login.pending_user") else {
        return Ok(redirect!(sessions::create));
    };
    let Some(mut user) = User::find(user_id).await? else {
        return Ok(redirect!(sessions::create));
    };

    let (key, limit) = (two_factor::limit_key(user.id), two_factor::limit());
    rate_limit::check(&key, limit).await??;

    let passed = match (&form.code, &form.recovery_code) {
        (Some(code), _) => two_factor::accept(&user, code).await?,
        (None, Some(recovery)) => use_recovery_code(&mut user, recovery).await?,
        (None, None) => false,
    };

    if !passed {
        rate_limit::hit(&key, limit).await?;
        invalid!(code => "That code didn't work. Check your authenticator app and try again.");
    }
    rate_limit::clear(&key).await?;

    sign_in::refuse_if_blocked(&user)?;

    let remember = session.get::<bool>("login.remember").unwrap_or(false);
    session.forget("login.pending_user");
    session.forget("login.remember");
    auth.login(&user).remember(remember).await?;

    Ok(Redirect::intended(home::show, ()))
}

/// A recovery code works once: it's removed as soon as it's used.
async fn use_recovery_code(user: &mut User, given: &str) -> laravel::Result<bool> {
    let Some(stored) = user.two_factor_recovery_codes.as_ref() else {
        return Ok(false);
    };

    let mut codes: Vec<String> = serde_json::from_str(stored).unwrap_or_default();
    let given = given.trim().to_lowercase();
    let Some(index) = codes.iter().position(|code| *code == given) else {
        return Ok(false);
    };

    codes.remove(index);
    update!(user {
        two_factor_recovery_codes: serde_json::to_string(&codes)?
    })
    .await?;

    Ok(true)
}
