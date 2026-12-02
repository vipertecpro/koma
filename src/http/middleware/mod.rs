mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::models::{DeskPolicy, Standing, User};

/// The framework already sends X-Frame-Options and X-Content-Type-Options. These close the next
/// gaps; the full Content Security Policy arrives with the security milestone...
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    next.run(request)
        .await
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "camera=(self), microphone=(self), geolocation=()")
        .with_header("cross-origin-opener-policy", "same-origin")
}

/// Signs out anyone banned or suspended while they were browsing, and notes when people were
/// last seen, at most once every five minutes so it doesn't write on every request.
#[middleware]
pub async fn account_guard(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };

    if user.standing() != Standing::Active {
        auth.logout().await?;

        return Ok(Redirect::to("/login")
            .with("status", "You've been signed out because of an action on your account.")
            .into_response());
    }

    let now = laravel::now().timestamp().as_second();
    if user.last_seen_at.is_none_or(|seen| seen.as_second() < now - 300) {
        let user_id = user.id;
        db::query!("UPDATE users SET last_seen_at = now() WHERE id = {user_id}")
            .update()
            .await?;
    }

    Ok(next.run(request).await)
}

/// Sends people who haven't verified their email or finished joining to the right step.
#[middleware]
pub async fn onboarded(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await? {
        if user.email_verified_at.is_none() {
            return Ok(Redirect::to("/verify").into_response());
        }

        if user.onboarded_at.is_none() {
            return Ok(Redirect::to("/welcome").into_response());
        }
    }

    Ok(next.run(request).await)
}

/// The Desk answers 404 to everyone without access. In production, staff must also use
/// two-step sign-in before they can open it.
#[middleware]
pub async fn desk_access(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Err(laravel::abort(404));
    };

    user.authorize(DeskPolicy::view, ()).await?;

    if laravel::config().app.env.is_production() && !user.has_two_factor() {
        return Ok(Redirect::to("/settings/security")
            .with("status", "Staff need two-step sign-in before opening The Desk.")
            .into_response());
    }

    Ok(next.run(request).await)
}
