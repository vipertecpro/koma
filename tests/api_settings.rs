//! Settings, other fans' watchlists and fan cards over `/api/v1`: each endpoint answers only the
//! fan it belongs to, needs the current password where the website does, and never returns a
//! secret twice or another fan's email.

mod support;

use app::actions::{tokens, watchlist};
use app::models::{Series, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const PASSWORD: &str = "correct horse battery";

async fn fan_with_password() -> User {
    create!(User::factory() { password: PASSWORD }).await.unwrap()
}

async fn watch(user: &User, series: &Series, status: &str) {
    let (user_id, series_id) = (user.id, series.id);
    db::query!(
        "INSERT INTO watchlist_entries (user_id, series_id, status, progress, created_at, updated_at) \
         VALUES ({user_id}, {series_id}, {status}, 3, now(), now())"
    )
    .insert()
    .await
    .unwrap();
}

#[laravel::test]
async fn every_settings_endpoint_needs_a_full_token(app: Application) {
    let unverified = User::factory().unverified().create().await.unwrap();
    let setup_token = tokens::issue(&unverified, "phone").await.unwrap();

    let watchlist = format!("/api/v1/users/{}/watchlist", unverified.handle);
    let card = format!("/api/v1/users/{}/card", unverified.handle);
    let routes = [
        ("GET", "/api/v1/me/security"),
        ("POST", "/api/v1/me/profile"),
        ("PUT", "/api/v1/me/email"),
        ("PUT", "/api/v1/me/password"),
        ("POST", "/api/v1/me/two-factor"),
        ("DELETE", "/api/v1/me/two-factor"),
        ("POST", "/api/v1/me/two-factor/confirmation"),
        ("POST", "/api/v1/me/recovery-codes"),
        ("DELETE", "/api/v1/me/devices/1"),
        ("DELETE", "/api/v1/me/browser-sessions"),
        ("GET", watchlist.as_str()),
        ("GET", card.as_str()),
    ];

    for (method, path) in routes {
        for token in [None, Some(setup_token.as_str())] {
            let request = match method {
                "GET" => app.get(path),
                "POST" => app.post(path),
                "PUT" => app.put(path),
                _ => app.delete(path),
            };
            let request = match token {
                Some(token) => request.token(token),
                None => request,
            };
            request.await.assert_status(401);
        }
    }
}

#[laravel::test]
async fn editing_the_profile_from_the_app_redraws_the_photo(app: Application) {
    let disk = storage::fake("public").unwrap();
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.post("/api/v1/me/profile")
        .token(&token)
        .form([("name", "Mio"), ("handle", other.handle.as_str())])
        .await
        .assert_invalid(&["handle"]);

    // A phone photo with its orientation tag: stored upright, with no camera data left in it.
    let response = app
        .post("/api/v1/me/profile")
        .token(&token)
        .attach("avatar", Attachment::from_path("tests/fixtures/sideways.jpg"))
        .form([("name", "Mio"), ("handle", "mio.sings"), ("bio", "Idol fan")])
        .await;
    response.assert_ok().assert_json_path("profile.handle", "mio.sings");

    let path = User::find(fan.id).await.unwrap().unwrap().avatar_path.unwrap();
    disk.assert_exists(&path).await;
    let stored = storage::disk("public").unwrap().get(&path).await.unwrap();
    assert!(!stored.windows(4).any(|bytes| bytes == b"Exif"));
}

#[laravel::test]
async fn changing_the_password_from_the_app_signs_every_other_phone_out(app: Application) {
    let fan = fan_with_password().await;
    let this_phone = tokens::issue(&fan, "this phone").await.unwrap();
    let other_phone = tokens::issue(&fan, "other phone").await.unwrap();

    app.put("/api/v1/me/password")
        .token(&this_phone)
        .json(json!({ "current_password": "wrong", "password": "a brand new passphrase", "password_confirmation": "a brand new passphrase" }))
        .await
        .assert_invalid(&["current_password"]);

    let response = app
        .put("/api/v1/me/password")
        .token(&this_phone)
        .json(json!({ "current_password": PASSWORD, "password": "a brand new passphrase", "password_confirmation": "a brand new passphrase" }))
        .await;
    response.assert_ok();
    let fresh = response.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/me").token(&other_phone).await.assert_status(401);
    app.get("/api/v1/me").token(&this_phone).await.assert_status(401);
    app.get("/api/v1/me").token(&fresh).await.assert_ok();
}

#[laravel::test]
async fn two_step_sign_in_from_the_app_shows_each_secret_once(app: Application) {
    let fan = fan_with_password().await;
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.post("/api/v1/me/two-factor")
        .token(&token)
        .json(json!({ "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);
    app.post("/api/v1/me/two-factor/confirmation")
        .token(&token)
        .json(json!({ "code": "123456" }))
        .await
        .assert_status(409);

    let started = app
        .post("/api/v1/me/two-factor")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await;
    started.assert_status(201);
    let secret = started.json()["secret"].as_str().unwrap().to_owned();
    assert!(
        started.json()["otpauth_url"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://")
    );

    let security = app.get("/api/v1/me/security").token(&token).await;
    security
        .assert_ok()
        .assert_json_path("setup_pending", true)
        .assert_dont_see(&secret);

    app.post("/api/v1/me/two-factor/confirmation")
        .token(&token)
        .json(json!({ "code": "000000" }))
        .await
        .assert_invalid(&["code"]);
    let confirmed = app
        .post("/api/v1/me/two-factor/confirmation")
        .token(&token)
        .json(json!({ "code": support::code_now(&secret, &fan.email) }))
        .await;
    confirmed.assert_ok();
    let codes: Vec<String> = serde_json::from_value(confirmed.json()["recovery_codes"].clone()).unwrap();
    assert_eq!(codes.len(), 8);

    let security = app.get("/api/v1/me/security").token(&token).await;
    security
        .assert_json_path("two_factor", true)
        .assert_json_path("recovery_codes_left", 8)
        .assert_dont_see(&codes[0])
        .assert_dont_see(&secret);

    app.post("/api/v1/me/two-factor")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn a_two_step_setup_belongs_to_the_phone_that_started_it(app: Application) {
    let fan = fan_with_password().await;
    let first = tokens::issue(&fan, "first phone").await.unwrap();
    let second = tokens::issue(&fan, "second phone").await.unwrap();

    let started = app
        .post("/api/v1/me/two-factor")
        .token(&first)
        .json(json!({ "password": PASSWORD }))
        .await;
    started.assert_status(201);
    let secret = started.json()["secret"].as_str().unwrap().to_owned();
    let code = support::code_now(&secret, &fan.email);

    app.get("/api/v1/me/security")
        .token(&second)
        .await
        .assert_json_path("setup_pending", false);
    app.post("/api/v1/me/two-factor/confirmation")
        .token(&second)
        .json(json!({ "code": code }))
        .await
        .assert_status(409);

    app.post("/api/v1/me/two-factor/confirmation")
        .token(&first)
        .json(json!({ "code": code }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn recovery_codes_and_turning_two_step_off_need_the_password(app: Application) {
    let mut fan = fan_with_password().await;
    support::enable_two_factor(&mut fan, &["aaaaa-bbbbb"]).await;
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let codes = ["aaaaa-bbbbb".to_owned()];

    app.post("/api/v1/me/recovery-codes")
        .token(&token)
        .json(json!({ "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);
    let replaced = app
        .post("/api/v1/me/recovery-codes")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await;
    replaced.assert_ok();
    let new_codes: Vec<String> = serde_json::from_value(replaced.json()["recovery_codes"].clone()).unwrap();
    assert!(!new_codes.contains(&codes[0]));

    app.delete("/api/v1/me/two-factor")
        .token(&token)
        .json(json!({ "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);
    app.delete("/api/v1/me/two-factor")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await
        .assert_no_content();
    assert!(!User::find(fan.id).await.unwrap().unwrap().has_two_factor());
    app.post("/api/v1/me/recovery-codes")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn a_fan_signs_out_only_their_own_phones(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let this_phone = tokens::issue(&fan, "this phone").await.unwrap();
    let old_phone = tokens::issue(&fan, "old phone").await.unwrap();
    let strangers_phone = tokens::issue(&stranger, "their phone").await.unwrap();
    let id_of = async |name: &str| {
        db::query!("SELECT id FROM api_tokens WHERE name = {name}")
            .scalar::<i64>()
            .await
            .unwrap()
            .unwrap()
    };

    let security = app.get("/api/v1/me/security").token(&this_phone).await;
    security.assert_ok().assert_dont_see("their phone");
    let devices = security.json()["devices"].as_array().unwrap().clone();
    assert_eq!(devices.len(), 2);
    assert!(
        devices
            .iter()
            .any(|device| device["name"] == "this phone" && device["current"] == true)
    );

    app.delete(format!("/api/v1/me/devices/{}", id_of("their phone").await))
        .token(&this_phone)
        .await
        .assert_not_found();
    app.get("/api/v1/me").token(&strangers_phone).await.assert_ok();

    app.delete(format!("/api/v1/me/devices/{}", id_of("old phone").await))
        .token(&this_phone)
        .await
        .assert_no_content();
    app.get("/api/v1/me").token(&old_phone).await.assert_status(401);
    app.get("/api/v1/me").token(&this_phone).await.assert_ok();
}

async fn browser_sessions_of(user_id: i64) -> i64 {
    db::query!("SELECT count(*) FROM sessions WHERE user_id = {user_id}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap_or(0)
}

#[laravel::test]
async fn signing_out_every_browser_from_the_app_needs_the_password(app: Application) {
    let fan = fan_with_password().await;
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let fan_id = fan.id;
    db::query!(
        "INSERT INTO sessions (id, user_id, ip_address, user_agent, payload, last_activity) \
         VALUES ('a-browser', {fan_id}, '127.0.0.1', 'Firefox', '', now())"
    )
    .insert()
    .await
    .unwrap();

    app.delete("/api/v1/me/browser-sessions")
        .token(&token)
        .json(json!({ "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);
    assert_eq!(browser_sessions_of(fan_id).await, 1);
    app.delete("/api/v1/me/browser-sessions")
        .token(&token)
        .json(json!({ "password": PASSWORD }))
        .await
        .assert_no_content();
    assert_eq!(browser_sessions_of(fan_id).await, 0);
    // The phones stay signed in.
    app.get("/api/v1/me").token(&token).await.assert_ok();
}

#[laravel::test]
async fn another_fans_watchlist_follows_the_website_rules(app: Application) {
    let reader = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let banned = User::factory().create().await.unwrap();
    let series = Series::factory().create().await.unwrap();
    watch(&fan, &series, "watching").await;
    watch(&banned, &series, "completed").await;
    let banned_id = banned.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {banned_id}")
        .update()
        .await
        .unwrap();

    app.get(format!("/api/v1/users/{}/watchlist", fan.handle))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_json_path("data.0.series.slug", series.slug.as_str())
        .assert_json_path("data.0.status", "watching")
        .assert_dont_see(&fan.email);
    app.get(format!("/api/v1/users/{}/watchlist", banned.handle))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.get("/api/v1/users/nobody_here/watchlist")
        .acting_as(&reader)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_watchlist_pages_by_cursor_without_repeating_a_line(_app: Application) {
    let fan = User::factory().create().await.unwrap();
    for _ in 0..5 {
        let series = Series::factory().create().await.unwrap();
        watch(&fan, &series, "planned").await;
    }

    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let (lines, next) = watchlist::lines(fan.id, cursor.as_deref(), 2).await.unwrap();
        seen.extend(lines.into_iter().map(|line| line.series.id));
        match next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(seen.len(), 5);
    assert_eq!(unique.len(), 5);

    // A cursor that doesn't parse starts from the top.
    let (lines, _) = watchlist::lines(fan.id, Some("nonsense"), 2).await.unwrap();
    assert_eq!(lines.len(), 2);
}

#[laravel::test]
async fn another_fans_card_follows_the_website_rules(app: Application) {
    let reader = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let banned = User::factory().create().await.unwrap();
    let banned_id = banned.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {banned_id}")
        .update()
        .await
        .unwrap();

    app.get(format!("/api/v1/users/{}/card", fan.handle))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_json_path("card.profile.handle", fan.handle.as_str())
        .assert_dont_see(&fan.email);
    app.get(format!("/api/v1/users/{}/card", banned.handle))
        .acting_as(&reader)
        .await
        .assert_not_found();

    // A suspended reader's token answers nothing, here as everywhere.
    let suspended = User::factory().create().await.unwrap();
    let suspended_id = suspended.id;
    let token = tokens::issue(&suspended, "phone").await.unwrap();
    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {suspended_id}")
        .update()
        .await
        .unwrap();
    app.get(format!("/api/v1/users/{}/card", fan.handle))
        .token(&token)
        .await
        .assert_status(401);
    app.get(format!("/api/v1/users/{}/watchlist", fan.handle))
        .token(&token)
        .await
        .assert_status(401);
}
