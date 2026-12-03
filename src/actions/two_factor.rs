//! Two-step sign-in with authenticator apps (TOTP, RFC 6238), the same codes Google
//! Authenticator, 1Password and Authy show.

use laravel::cache;
use laravel::crypt;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::time::Timestamp;
use totp_rs::{Algorithm, Builder, Secret, Totp};

use crate::models::User;

/// Twenty wrong codes lock an account's two-step sign-in, however many addresses the guesses come
/// from, and it then allows about one more an hour: a million six-digit codes can't be walked one
/// IP at a time. A right code clears the count.
pub fn limit() -> Limit {
    Limit::per_day(20)
}

/// The rate-limit key for `user_id`'s two-step codes, shared by the web and the app.
pub fn limit_key(user_id: i64) -> String {
    format!("two-step:{user_id}")
}

/// A fresh base32 secret to show once, as a QR code and as text.
pub fn new_secret() -> String {
    Secret::generate().to_base32()
}

/// Whether `code` is the current code for `secret`, allowing one 30-second step of clock drift.
/// Used once, when two-step sign-in is turned on; signing in goes through `accept`.
pub fn verify(secret: &str, account: &str, code: &str) -> bool {
    step_of(secret, account, code, now()).is_some()
}

/// Accepts a sign-in code once. The 30-second step it belongs to is recorded, and a code from
/// that step or an earlier one is refused, so a code seen over a shoulder can't be used again.
pub async fn accept(user: &User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = user.two_factor_secret.as_ref() else {
        return Ok(false);
    };
    let Some(step) = step_of(secret, &user.email, code, now()) else {
        return Ok(false);
    };
    let (user_id, step) = (user.id, i64::try_from(step)?);

    Ok(db::query!(
        "UPDATE users SET two_factor_last_step = {step} \
         WHERE id = {user_id} AND (two_factor_last_step IS NULL OR two_factor_last_step < {step})"
    )
    .update()
    .await?
        == 1)
}

/// The 30-second step `code` belongs to, allowing one step of clock drift either way.
fn step_of(secret: &str, account: &str, code: &str, now: u64) -> Option<u64> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if code.len() != 6 {
        return None;
    }

    // totp-rs compares in constant time, so the response time says nothing about how close a guess was.
    totp(secret, account).ok()?.check(&code, now)
}

fn now() -> u64 {
    u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default()
}

/// The `otpauth://` URL an authenticator app reads from the QR code.
pub fn setup_url(secret: &str, account: &str) -> laravel::Result<String> {
    Ok(totp(secret, account)?.to_url()?)
}

/// The setup URL drawn as an inline SVG QR code, so no image leaves the server.
pub fn qr_svg(url: &str) -> laravel::Result<String> {
    let code =
        qrcode::QrCode::new(url.as_bytes()).map_err(|error| laravel::Error::msg(format!("QR code: {error:?}")))?;

    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build())
}

/// Eight single-use codes for when the phone is lost, like `k4p9w-2xq7m`.
pub fn recovery_codes() -> Vec<String> {
    (0..8)
        .map(|_| format!("{}-{}", str::random(5), str::random(5)).to_lowercase())
        .collect()
}

fn totp(secret: &str, account: &str) -> laravel::Result<Totp> {
    Ok(Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(Secret::try_from_base32(secret)?)
        .with_issuer(Some("Koma"))
        .with_account_name(account)
        .build()?)
}

/// How long a new secret waits for its first code before setup has to start again.
const SETUP_MINUTES: i64 = 15;

/// Who started a setup: one browser session or one phone's token. Only they see the waiting
/// secret and may confirm it, so another session of the same account (a stolen one, say) can't
/// read the secret or take the recovery codes.
pub enum Starter<'a> {
    Session(&'a str),
    Token(i64),
}

impl Starter<'_> {
    fn mark(&self) -> String {
        match self {
            Starter::Session(id) => format!("session:{id}"),
            Starter::Token(id) => format!("token:{id}"),
        }
    }
}

/// Starts setup: a new secret waits, encrypted, until the person proves their authenticator app
/// has it. It waits on the server, marked with who started it, so the website and the app share
/// one flow. Does nothing (and returns None) when two-step sign-in is already on.
pub async fn begin_setup(user: &User, starter: Starter<'_>) -> laravel::Result<Option<String>> {
    if user.has_two_factor() {
        return Ok(None);
    }

    let secret = new_secret();
    cache::put(
        &setup_key(user.id),
        format!("{}|{}", starter.mark(), crypt::encrypt_string(&secret)?),
        SETUP_MINUTES.minutes(),
    )
    .await?;

    Ok(Some(secret))
}

/// The secret waiting for its first code, if `starter` started it and it hasn't timed out.
pub async fn pending_secret(user: &User, starter: Starter<'_>) -> laravel::Result<Option<String>> {
    if user.has_two_factor() {
        return Ok(None);
    }

    let Some(stored) = cache::get::<String>(&setup_key(user.id)).await? else {
        return Ok(None);
    };

    Ok(match stored.split_once('|') {
        Some((mark, sealed)) if mark == starter.mark() => crypt::decrypt_string(sealed).ok(),
        _ => None,
    })
}

/// What confirming a code came to.
pub enum Confirmation {
    /// Two-step sign-in is on; these recovery codes are shown once and never again.
    On(Vec<String>),
    WrongCode,
    NoSetup,
}

/// Turns two-step sign-in on once the app shows the right code for the waiting secret.
pub async fn confirm_setup(user: &mut User, starter: Starter<'_>, code: &str) -> laravel::Result<Confirmation> {
    let Some(secret) = pending_secret(user, starter).await? else {
        return Ok(Confirmation::NoSetup);
    };
    if !verify(&secret, &user.email, code) {
        return Ok(Confirmation::WrongCode);
    }

    // A double tap sends the same right code twice. Only one may write recovery codes, or the
    // other's answer would show codes that no longer work.
    let lock = account_lock(user.id)?;
    if !lock.acquire().await? {
        return Ok(Confirmation::NoSetup);
    }
    let result = async {
        let fresh = User::find(user.id).await?;
        if fresh.as_ref().is_none_or(User::has_two_factor) {
            return Ok(Confirmation::NoSetup);
        }

        let codes = recovery_codes();
        update!(user {
            two_factor_secret: &secret,
            two_factor_recovery_codes: serde_json::to_string(&codes)?,
            two_factor_confirmed_at: laravel::now(),
        })
        .await?;
        cache::forget(&setup_key(user.id)).await?;

        Ok(Confirmation::On(codes))
    }
    .await;
    lock.release().await?;

    result
}

pub async fn turn_off(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;
    cache::forget(&setup_key(user.id)).await?;

    Ok(())
}

/// Replaces every recovery code, so a printed list that went missing stops working. Returns the
/// new codes to show once, or None when two-step sign-in is off.
pub async fn replace_recovery_codes(user: &mut User) -> laravel::Result<Option<Vec<String>>> {
    if !user.has_two_factor() {
        return Ok(None);
    }

    // A double tap would write two lists and show the overwritten one: only one may run.
    let lock = account_lock(user.id)?;
    if !lock.acquire().await? {
        return Ok(None);
    }
    let codes = recovery_codes();
    let written = update!(user {
        two_factor_recovery_codes: serde_json::to_string(&codes)?
    })
    .await;
    lock.release().await?;
    written?;

    Ok(Some(codes))
}

/// Held while two-step sign-in or the recovery codes change, so two requests at once can't both
/// write. Held in the database-backed cache, and dropped after half a minute if a request dies.
pub fn account_lock(user_id: i64) -> laravel::Result<cache::Lock> {
    cache::lock(&format!("two-step-change:{user_id}"), 30.seconds())
}

/// How many recovery codes are left unused: the count, never the codes.
pub fn recovery_codes_left(user: &User) -> usize {
    user.two_factor_recovery_codes
        .as_ref()
        .and_then(|stored| serde_json::from_str::<Vec<String>>(stored).ok())
        .map_or(0, |codes| codes.len())
}

fn setup_key(user_id: i64) -> String {
    format!("two-step-setup:{user_id}")
}
