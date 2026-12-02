//! Two-step sign-in with authenticator apps (TOTP, RFC 6238), the same codes Google
//! Authenticator, 1Password and Authy show.

use laravel::str;
use totp_rs::{Algorithm, Secret, TOTP};

/// A fresh base32 secret to show once, as a QR code and as text.
pub fn new_secret() -> String {
    Secret::generate_secret().to_encoded().to_string()
}

/// Whether `code` is the current code for `secret`, allowing one 30-second step of clock drift.
pub fn verify(secret: &str, account: &str, code: &str) -> bool {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();

    totp(secret, account)
        .map(|totp| totp.check_current(&code).unwrap_or(false))
        .unwrap_or(false)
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
