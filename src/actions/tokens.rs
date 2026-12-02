//! Personal access tokens for the mobile app. The plain token is shown once; the database
//! keeps only its SHA-256 hash.

use laravel::db;
use laravel::model::create;
use sha2::{Digest, Sha256};

use crate::models::{ApiToken, User};

/// Issues a token named after the device, returning the plain text to hand to the client.
pub async fn issue(user: &User, device: &str) -> laravel::Result<String> {
    let plain = format!("koma_{}", laravel::str::random(48));

    create!(ApiToken {
        user_id: user.id,
        name: device.chars().take(100).collect::<String>(),
        token_hash: hash(&plain),
    })
    .await?;

    Ok(plain)
}

pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub async fn revoke(token: &str) -> laravel::Result<()> {
    let hash = hash(token);

    db::query!("DELETE FROM api_tokens WHERE token_hash = {hash}")
        .delete()
        .await?;

    Ok(())
}
