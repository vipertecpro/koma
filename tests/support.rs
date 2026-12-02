//! Shared helpers for the feature tests. Each test file includes it with `mod support;`.
#![allow(dead_code)]

use app::models::User;
use laravel::db;
use laravel::model::update;
use totp_rs::{Algorithm, Secret, TOTP};

/// Gives `user` a staff role by its slug, such as "moderator".
pub async fn grant(user: &User, role: &str) {
    let user_id = user.id;
    db::query!("INSERT INTO role_user (user_id, role_id) SELECT {user_id}, id FROM roles WHERE slug = {role}")
        .insert()
        .await
        .unwrap();
}

/// Turns two-step sign-in on with a known secret and returns it.
pub async fn enable_two_factor(user: &mut User, recovery: &[&str]) -> String {
    let secret = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP".to_owned();
    let codes: Vec<String> = recovery.iter().map(|code| code.to_string()).collect();

    update!(user {
        two_factor_secret: &secret,
        two_factor_recovery_codes: serde_json::to_string(&codes).unwrap(),
        two_factor_confirmed_at: laravel::now(),
    })
    .await
    .unwrap();

    secret
}

/// The code an authenticator app shows right now.
pub fn code_now(secret: &str, account: &str) -> String {
    let bytes = Secret::Encoded(secret.to_owned()).to_bytes().unwrap();
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some("Koma".into()),
        account.to_owned(),
    )
    .unwrap()
    .generate_current()
    .unwrap()
}
