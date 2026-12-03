//! Personal access tokens for the mobile app. The plain token is shown once; the database
//! keeps only its SHA-256 hash.
//!
//! A token has a scope. An account that is set up (verified email, finished the welcome steps)
//! gets a `full` token. Any other account gets a `setup` token, which only the verify and welcome
//! endpoints accept (`services::api_tokens::SetupTokens`) and which ends a day after it was issued.
//! When setup finishes, `upgrade` swaps it for a `full` one, so a token never gains rights in place.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::models::{ApiToken, User};

/// A token unused this long stops working; every use moves the date on (see `services::api_tokens`).
const IDLE_DAYS: i64 = 90;
/// A setup token isn't moved on by use: a day is plenty to type a code and pick some interests.
const SETUP_HOURS: i64 = 24;

pub const FULL: &str = "full";
pub const SETUP: &str = "setup";

/// Issues a token named after the device, returning the plain text to hand to the client. The
/// scope follows the account: `full` only once it's set up.
pub async fn issue(user: &User, device: &str) -> laravel::Result<String> {
    let plain = format!("koma_{}", laravel::str::random(48));
    let (scope, hours) = match user.is_set_up() {
        true => (FULL, IDLE_DAYS * 24),
        false => (SETUP, SETUP_HOURS),
    };

    create!(ApiToken {
        user_id: user.id,
        name: device.chars().take(100).collect::<String>(),
        token_hash: hash(&plain),
        expires_at: laravel::now().timestamp() + hours.hours(),
        scope,
    })
    .await?;

    Ok(plain)
}

pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// The token the request was signed with, when it's still live.
pub async fn current(request: &Request) -> laravel::Result<Option<ApiToken>> {
    let Some(token) = request.bearer_token() else {
        return Ok(None);
    };

    ApiToken::query()
        .filter(ApiToken::token_hash.eq(hash(token)))
        .filter(ApiToken::expires_at.gt(laravel::now()))
        .first()
        .await
}

/// Trades a `setup` token for a `full` one once `user` is set up, returning the new token. A
/// `full` token, or an account that isn't set up yet, gets `None` and keeps what it has.
pub async fn upgrade(request: &Request, user: &User) -> laravel::Result<Option<String>> {
    if !user.is_set_up() {
        return Ok(None);
    }
    let Some(token) = current(request).await? else {
        return Ok(None);
    };
    if token.scope != SETUP || token.user_id != user.id {
        return Ok(None);
    }

    // Two requests racing with the same setup token can't both walk away with a full one.
    let id = token.id;
    if db::query!("DELETE FROM api_tokens WHERE id = {id}").delete().await? == 0 {
        return Ok(None);
    }

    Ok(Some(issue(user, &token.name).await?))
}

/// Signs every phone out: after a password change or reset, a suspension or a ban.
pub async fn revoke_all(user_id: i64) -> laravel::Result<()> {
    db::query!("DELETE FROM api_tokens WHERE user_id = {user_id}")
        .delete()
        .await?;

    Ok(())
}

/// Revokes every token of the account except `keep`, the phone asking (none when the website
/// asks): an email change signs every other device out.
pub async fn revoke_others(user_id: i64, keep: Option<i64>) -> laravel::Result<()> {
    let keep = keep.unwrap_or(0);
    db::query!("DELETE FROM api_tokens WHERE user_id = {user_id} AND id <> {keep}")
        .delete()
        .await?;

    Ok(())
}

pub async fn revoke(token: &str) -> laravel::Result<()> {
    let hash = hash(token);

    db::query!("DELETE FROM api_tokens WHERE token_hash = {hash}")
        .delete()
        .await?;

    Ok(())
}

/// One phone signed in to the account, as Settings lists it. The token itself never leaves.
#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub last_used: Option<String>,
    /// The phone asking, when the API lists them.
    pub current: bool,
}

/// The account's live phone sign-ins, newest first. `current` is the token asking, if any.
pub async fn devices(user_id: i64, current: Option<i64>) -> laravel::Result<Vec<Device>> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user_id))
        .filter(ApiToken::expires_at.gt(laravel::now()))
        .order_by(ApiToken::created_at.desc())
        .limit(50)
        .get()
        .await?;

    Ok(tokens
        .iter()
        .map(|token| Device {
            id: token.id,
            name: token.name.clone(),
            last_used: token.last_used_at.map(|at| at.strftime("%-d %b %Y").to_string()),
            current: Some(token.id) == current,
        })
        .collect())
}

/// Signs one of the account's phones out. Another account's token id matches nothing, so this
/// returns false rather than saying whether it exists.
pub async fn revoke_device(user_id: i64, id: i64) -> laravel::Result<bool> {
    Ok(
        db::query!("DELETE FROM api_tokens WHERE id = {id} AND user_id = {user_id}")
            .delete()
            .await?
            > 0,
    )
}
