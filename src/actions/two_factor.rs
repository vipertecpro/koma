//! Two-step sign-in with authenticator apps (TOTP, RFC 6238), the same codes Google
//! Authenticator, 1Password and Authy show.

use laravel::db;
use laravel::rate_limit::Limit;
use laravel::str;
use totp_rs::{Algorithm, Secret, TOTP};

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
    Secret::generate_secret().to_encoded().to_string()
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
    let totp = totp(secret, account).ok()?;
    let step = now / 30;

    [step.saturating_sub(1), step, step + 1]
        .into_iter()
        .find(|candidate| same(&totp.generate(candidate * 30), &code))
}

/// Compares two codes in constant time, so the response time says nothing about how close a guess was.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn now() -> u64 {
    u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default()
}

/// The `otpauth://` URL an authenticator app reads from the QR code.
pub fn setup_url(secret: &str, account: &str) -> laravel::Result<String> {
    Ok(totp(secret, account)?.get_url())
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

fn totp(secret: &str, account: &str) -> laravel::Result<TOTP> {
    let bytes = Secret::Encoded(secret.to_owned()).to_bytes()?;

    Ok(TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some("Koma".into()),
        account.to_owned(),
    )?)
}
