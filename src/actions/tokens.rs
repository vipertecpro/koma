//! Personal access tokens for the mobile app. The plain token is shown once; the database
//! keeps only its SHA-256 hash.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::{ApiToken, User};

/// A token unused this long stops working; every use moves the date on (see `services::api_tokens`).
const IDLE_DAYS: i64 = 90;

/// Issues a token named after the device, returning the plain text to hand to the client.
pub async fn issue(user: &User, device: &str) -> laravel::Result<String> {
    let plain = format!("koma_{}", laravel::str::random(48));

    create!(ApiToken {
        user_id: user.id,
        name: device.chars().take(100).collect::<String>(),
        token_hash: hash(&plain),
        expires_at: laravel::now().timestamp() + (IDLE_DAYS * 24).hours(),
    })
    .await?;

    Ok(plain)
}

pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Signs every phone out: after a password change or reset, a suspension or a ban.
pub async fn revoke_all(user_id: i64) -> laravel::Result<()> {
    db::query!("DELETE FROM api_tokens WHERE user_id = {user_id}")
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
