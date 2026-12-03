//! Email verification by six-digit code rather than a link, so the same flow works inside the
//! mobile app, where opening a link would leave the app.
//!
//! A code proves one address: the account's own while it's unverified, or the new one while an
//! email change waits (`User::pending_email`). The code is stored with that address, so a code
//! sent to one address can never verify another, even if the pending address changes meanwhile.

use laravel::cache;
use laravel::db;
use laravel::mail::{self, Address};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::mail::VerificationCode;
use crate::models::User;

const MINUTES: u32 = 15;
/// Wrong guesses one code survives. The routes are throttled too, but a throttle refills; this
/// doesn't, so a code is good for five guesses at a million values and then a new one is needed.
const ATTEMPTS: i64 = 5;
/// Codes one account is sent in a day, whoever asks and from wherever. Past this, asking again
/// quietly sends nothing, so nobody can use Koma to flood an inbox.
pub const SENDS_PER_DAY: i64 = 10;
/// Wrong guesses one account gets in a day across all its codes. With five per code and ten codes
/// that would be fifty; this keeps a day's odds of guessing an unread code at 30 in a million.
const GUESSES_PER_DAY: i64 = 30;

/// What checking a code came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verified {
    /// The address is proved: the account's own is verified, or the pending one replaced it.
    Done,
    /// Wrong, expired, used up, or for an address the account no longer asks for.
    Wrong,
    /// The pending address was taken by another account before its code came back.
    Taken,
}

/// The address a code proves right now: the pending new one while a change waits, otherwise
/// the account's own.
pub fn address(user: &User) -> &str {
    user.pending_email.as_deref().unwrap_or(&user.email)
}

/// Emails a new code to the address that needs proving, replacing any earlier one. Only its hash
/// is kept, next to the address it went to.
pub async fn send_code(user: &User) -> laravel::Result<()> {
    let sent_today = cache::increment_or_add(&sends_key(user), 1, 1_i64.days()).await?;
    if sent_today > SENDS_PER_DAY {
        return Ok(());
    }

    let address = address(user).to_owned();
    let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);

    cache::put(
        &key(user),
        format!("{}:{address}", hash(&code)),
        (MINUTES as i64).minutes(),
    )
    .await?;
    cache::forget(&attempts_key(user)).await?;

    mail::to(Address::new(&address).with_name(&user.name))
        .send(VerificationCode {
            name: user.name.clone(),
            code,
            minutes: MINUTES,
        })
        .await?;

    Ok(())
}

/// Checks `code` against the latest one sent. A code works once, five wrong guesses use it up,
/// and thirty wrong guesses in a day stop every code for the rest of the day. The row changes
/// only if it still asks for the address the code went to, checked in the same statement.
pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<Verified> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();

    if cache::get::<i64>(&guesses_key(user)).await?.unwrap_or(0) >= GUESSES_PER_DAY {
        return Ok(Verified::Wrong);
    }
    let Some(stored) = cache::get::<String>(&key(user)).await? else {
        return Ok(Verified::Wrong);
    };
    let Some((expected, address)) = stored.split_once(':') else {
        return Ok(Verified::Wrong);
    };

    if expected != hash(&code) {
        // Counted atomically, so guesses sent in parallel can't share one count.
        cache::increment_or_add(&guesses_key(user), 1, 1_i64.days()).await?;
        let wrong = cache::increment_or_add(&attempts_key(user), 1, (MINUTES as i64).minutes()).await?;
        if wrong >= ATTEMPTS {
            forget(user).await?;
        }

        return Ok(Verified::Wrong);
    }

    forget(user).await?;

    let id = user.id;
    let outcome = if user.pending_email.as_deref() == Some(address) {
        let swapped = db::query!(
            "UPDATE users SET email = pending_email, pending_email = NULL, \
             email_verified_at = now(), updated_at = now() \
             WHERE id = {id} AND pending_email = {address} \
             AND NOT EXISTS (SELECT 1 FROM users other WHERE other.email = {address})"
        )
        .update()
        .await?;

        if swapped == 0 { Verified::Taken } else { Verified::Done }
    } else {
        let verified = db::query!(
            "UPDATE users SET email_verified_at = now(), updated_at = now() \
             WHERE id = {id} AND email = {address} AND email_verified_at IS NULL"
        )
        .update()
        .await?;

        if verified == 0 { Verified::Wrong } else { Verified::Done }
    };

    if let Some(fresh) = User::find(id).await? {
        *user = fresh;
    }

    Ok(outcome)
}

/// Drops the waiting code, as when a pending change is cancelled.
pub async fn forget(user: &User) -> laravel::Result<()> {
    cache::forget(&key(user)).await?;
    cache::forget(&attempts_key(user)).await?;

    Ok(())
}

fn key(user: &User) -> String {
    format!("verify-email:{}", user.id)
}

fn attempts_key(user: &User) -> String {
    format!("verify-email-attempts:{}", user.id)
}

fn sends_key(user: &User) -> String {
    format!("verify-email-sends:{}", user.id)
}

fn guesses_key(user: &User) -> String {
    format!("verify-email-guesses:{}", user.id)
}

fn hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}
