//! Shared helpers for the feature tests. Each test file includes it with `mod support;`.
#![allow(dead_code)]

use app::models::{Character, Episode, Series, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use totp_rs::{Algorithm, Builder, Secret};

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
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_step_duration(30)
        .with_secret(Secret::try_from_base32(secret).unwrap())
        .with_issuer(Some("Koma"))
        .with_account_name(account)
        .build()
        .unwrap()
        .generate_current()
        .to_string()
}

/// A finished series whose episodes all aired `days_ago` days ago (`None`: not aired yet).
pub async fn series_with_episodes(count: i32, days_ago: Option<i64>) -> Series {
    let series = create!(Series::factory() { episodes_count: count }).await.unwrap();
    let aired_at: Option<Timestamp> = days_ago.map(|days| laravel::now().timestamp() - (days * 24).hours());

    for number in 1..=count {
        create!(Episode {
            series_id: series.id,
            number,
            title: format!("Episode {number}"),
            aired_at,
            duration_minutes: 24,
        })
        .await
        .unwrap();
    }

    series
}

/// A character billed at `position` in each of `series`, as the catalogue importer links them.
pub async fn cast_in(series: &[&Series], position: i16) -> Character {
    let character = create!(Character::factory() {
        name_native: Some("竈門炭治郎".to_owned()),
        kind: Some("Human".to_owned()),
        series_count: series.len() as i32,
    })
    .await
    .unwrap();
    let character_id = character.id;

    for item in series {
        let series_id = item.id;
        db::query!(
            "INSERT INTO character_series (series_id, character_id, position) \
             VALUES ({series_id}, {character_id}, {position})"
        )
        .insert()
        .await
        .unwrap();
    }

    character
}
