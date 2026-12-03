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
/// Wrong guesses one code survives. The routes are throttled too, but a throttle refills; this
/// doesn't, so a code is good for five guesses at a million values and then a new one is needed.
const ATTEMPTS: i64 = 5;

/// Emails `user` a new code, replacing any earlier one. Only its hash is kept.
pub async fn send_code(user: &User) -> laravel::Result<()> {
    let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);

    cache::put(&key(user), hash(&code), (MINUTES as i64).minutes()).await?;
    cache::forget(&attempts_key(user)).await?;

    mail::to(user)
        .send(VerificationCode {
            name: user.name.clone(),
            code,
            minutes: MINUTES,
        })
        .await?;

    Ok(())
}

/// Marks the email verified when `code` matches the latest one sent. A code works once, and
/// after five wrong guesses it stops working altogether.
pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<bool> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    let Some(expected) = cache::get::<String>(&key(user)).await? else {
        return Ok(false);
    };

    if expected != hash(&code) {
        // Counted atomically, so guesses sent in parallel can't share one count.
        let wrong = cache::increment_or_add(&attempts_key(user), 1, (MINUTES as i64).minutes()).await?;
        if wrong >= ATTEMPTS {
            cache::forget(&key(user)).await?;
            cache::forget(&attempts_key(user)).await?;
        }

        return Ok(false);
    }

    cache::forget(&key(user)).await?;
    cache::forget(&attempts_key(user)).await?;
    update!(user {
        email_verified_at: laravel::now()
    })
    .await?;

    Ok(true)
}

fn key(user: &User) -> String {
    format!("verify-email:{}", user.id)
}

fn attempts_key(user: &User) -> String {
    format!("verify-email-attempts:{}", user.id)
}

fn hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}
