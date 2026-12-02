//! Email verification by six-digit code rather than a link, so the same flow works inside the
//! mobile app, where opening a link would leave the app.

use laravel::cache;
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::mail::VerificationCode;
use crate::models::User;

const MINUTES: u32 = 15;

/// Emails `user` a new code, replacing any earlier one. Only its hash is kept.
pub async fn send_code(user: &User) -> laravel::Result<()> {
    let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);

    cache::put(&key(user), hash(&code), (MINUTES as i64).minutes()).await?;

    mail::to(user)
        .send(VerificationCode {
            name: user.name.clone(),
            code,
            minutes: MINUTES,
        })
        .await?;

    Ok(())
}

/// Marks the email verified when `code` matches the latest one sent. A code works once.
pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<bool> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    let expected: Option<String> = cache::get(&key(user)).await?;

    if expected.as_deref() != Some(hash(&code).as_str()) {
        return Ok(false);
    }

    cache::forget(&key(user)).await?;
    update!(user {
        email_verified_at: laravel::now()
    })
    .await?;

    Ok(true)
}

fn key(user: &User) -> String {
    format!("verify-email:{}", user.id)
}

fn hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}
