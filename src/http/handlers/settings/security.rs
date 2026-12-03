use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::two_factor;
use crate::models::{ApiToken, User};

#[derive(Serialize)]
struct BrowserSession {
    ip_address: Option<String>,
    user_agent: Option<String>,
    last_active: String,
    current: bool,
}

#[derive(Serialize)]
struct Device {
    id: i64,
    name: String,
    last_used: Option<String>,
}

#[derive(Serialize)]
struct Setup {
    secret: String,
    qr_svg: String,
}

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let setup = match session.get::<String>("two_factor.setup_secret") {
        Some(secret) if !user.has_two_factor() => {
            let url = two_factor::setup_url(&secret, &user.email)?;
            Some(Setup {
                qr_svg: two_factor::qr_svg(&url)?,
                secret,
            })
        }
        _ => None,
    };
    let recovery_codes: Option<Vec<String>> = session.get("two_factor.recovery_codes");

    Ok(inertia::render(
        "Settings/Security",
        props! {
            two_factor => user.has_two_factor(),
            setup,
            recovery_codes,
            sessions => browser_sessions(&user, &session.id()).await?,
            devices => devices(&user).await?,
        },
    ))
}

async fn browser_sessions(user: &User, current_id: &str) -> laravel::Result<Vec<BrowserSession>> {
    let user_id = user.id;
    let rows = db::query!(
        "SELECT id, ip_address, user_agent, last_activity FROM sessions \
         WHERE user_id = {user_id} ORDER BY last_activity DESC LIMIT 20"
    )
    .select()
    .await?;

    let mut sessions = Vec::new();

    for row in rows {
        let id: String = row.try_get("id")?;
        let last_activity: laravel::time::Timestamp = row.try_get("last_activity")?;

        sessions.push(BrowserSession {
            ip_address: row.try_get("ip_address")?,
            user_agent: row.try_get("user_agent")?,
            last_active: last_activity.strftime("%-d %b, %H:%M UTC").to_string(),
            current: id == current_id,
        });
    }

    Ok(sessions)
}

async fn devices(user: &User) -> laravel::Result<Vec<Device>> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::created_at.desc())
        .get()
        .await?;

    Ok(tokens
        .iter()
        .map(|token| Device {
            id: token.id,
            name: token.name.clone(),
            last_used: token.last_used_at.map(|at| at.strftime("%-d %b %Y").to_string()),
        })
        .collect())
}
