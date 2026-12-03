//! The browsers signed in to an account, as Settings lists them on the website and in the app.

use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::User;

#[derive(Clone, Debug, Serialize)]
pub struct BrowserSession {
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub last_active: String,
    pub current: bool,
}

/// The account's twenty most recent browser sessions. `current` is the session asking, when the
/// website asks; the app has none.
pub async fn list(user_id: i64, current: Option<&str>) -> laravel::Result<Vec<BrowserSession>> {
    let rows = db::query!(
        "SELECT id, ip_address, user_agent, last_activity FROM sessions \
         WHERE user_id = {user_id} ORDER BY last_activity DESC LIMIT 20"
    )
    .select()
    .await?;

    let mut sessions = Vec::new();

    for row in rows {
        let id: String = row.try_get("id")?;
        let last_activity: Timestamp = row.try_get("last_activity")?;

        sessions.push(BrowserSession {
            ip_address: row.try_get("ip_address")?,
            user_agent: row.try_get("user_agent")?,
            last_active: last_activity.strftime("%-d %b, %H:%M UTC").to_string(),
            current: Some(id.as_str()) == current,
        });
    }

    Ok(sessions)
}

/// Signs every browser out, from the app, which has no session of its own to keep. Storing the
/// same password again gives a new hash, which fails every session's fingerprint check, and
/// deleting the rows makes it immediate. (The website's own page calls `Auth::update_password`,
/// which keeps the browser asking.)
pub async fn sign_out_all(user: &mut User, password: &Password) -> laravel::Result<()> {
    update!(user { password }).await?;

    let user_id = user.id;
    db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;

    Ok(())
}

/// Signs every other browser out, from the website, keeping the one asking. Re-storing the
/// password changes the fingerprint other sessions carry, and deleting their rows makes the
/// change immediate.
pub async fn sign_out_other_browsers(auth: &Auth<User>, session: &Session, password: &Password) -> laravel::Result<()> {
    auth.update_password(password).await?;

    if let Some(user_id) = auth.id().await? {
        let current = session.id();
        let user_id = user_id.to_string().parse::<i64>().unwrap_or_default();

        db::query!("DELETE FROM sessions WHERE user_id = {user_id} AND id <> {current}")
            .delete()
            .await?;
    }

    Ok(())
}
