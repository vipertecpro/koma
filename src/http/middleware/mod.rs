mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::config::app::Environment;
use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::models::{DeskPolicy, Standing, User};

/// Where artwork is hotlinked from: posters from MyAnimeList's CDN, character pictures from
/// Wikipedia's lead images. Avatars and covers people upload are served by Koma itself.
const IMAGE_HOSTS: &str = "https://cdn.myanimelist.net https://upload.wikimedia.org https://thumb.wikimedia.org";

/// The framework already sends X-Frame-Options and X-Content-Type-Options. This adds a strict
/// Content Security Policy: scripts run only with this response's nonce (and what they load),
/// so injected markup can't run code; nothing may frame Koma; forms post only to Koma. In
/// production, browsers are also told to use HTTPS for a year.
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let nonce = laravel::str::random(32);
    view::use_csp_nonce(&nonce);

    // Locally the policy only reports: Herd injects its own debugging scripts into every page, and
    // the console still lists anything Koma itself would break. Tests and servers enforce it.
    let header = match laravel::config().app.env == Environment::Local {
        true => "content-security-policy-report-only",
        false => "content-security-policy",
    };

    let response = next
        .run(request)
        .await
        .with_header(header, content_security_policy(&nonce))
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "camera=(self), microphone=(self), geolocation=()")
        .with_header("cross-origin-opener-policy", "same-origin");

    match laravel::config().app.env.is_production() {
        true => response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains"),
        false => response,
    }
}

fn content_security_policy(nonce: &str) -> String {
    // While Vite's dev server runs locally, the page also loads styles and fonts from it, and hot
    // updates over its WebSocket.
    let (dev, socket) = match dev_server() {
        Some(origin) => (
            format!(" {origin}"),
            format!(" {origin} {}", origin.replacen("http", "ws", 1)),
        ),
        None => (String::new(), String::new()),
    };

    [
        "default-src 'self'".to_owned(),
        format!("script-src 'nonce-{nonce}' 'strict-dynamic'"),
        // React sets style attributes (each series' own colours), which only 'unsafe-inline' allows.
        format!("style-src 'self' 'unsafe-inline'{dev}"),
        format!("img-src 'self' data: blob: {IMAGE_HOSTS}{dev}"),
        format!("font-src 'self'{dev}"),
        // track D: realtime. The realtime socket, when it lives on another origin.
        format!("connect-src 'self'{socket}{}", realtime_origin()),
        // Official trailers and free episodes play in YouTube's own player (privacy-enhanced mode).
        "frame-src https://www.youtube-nocookie.com".to_owned(),
        "frame-ancestors 'none'".to_owned(),
        "form-action 'self'".to_owned(),
        "base-uri 'none'".to_owned(),
        "object-src 'none'".to_owned(),
    ]
    .join("; ")
}

fn realtime_origin() -> String {
    crate::config::realtime::client()
        .map(|client| format!(" {}", client.origin()))
        .unwrap_or_default()
}

/// The dev server's origin, from the file Vite writes while it runs. Only ever read locally.
fn dev_server() -> Option<String> {
    if laravel::config().app.env != Environment::Local {
        return None;
    }

    let url = std::fs::read_to_string("public/hot").ok()?;
    let url = url.trim().trim_end_matches('/');

    (url.starts_with("http://") || url.starts_with("https://")).then(|| url.to_owned())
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

/// Refuses a channel grant with a plain `403` while realtime has no credentials, as production
/// does today. Clients are already told `realtime: null`; a stale tab or a script still asking
/// gets the same refusal as a channel it may not join, and the page keeps polling.
#[middleware]
pub async fn realtime_grants(request: Request, next: Next) -> laravel::Result<Response> {
    if !crate::routes::channels::signable() {
        return Err(laravel::abort(403));
    }

    Ok(next.run(request).await)
}
