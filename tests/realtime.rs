mod support;

use app::models::User;
use laravel::testing::prelude::*;
use serde_json::json;

fn own(user: &User) -> String {
    format!("private-users.{}", user.id)
}

#[laravel::test]
async fn a_fan_may_listen_on_their_own_channel_and_no_one_else_s(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();

    let grant = app
        .post("/broadcasting/auth")
        .acting_as(&fan)
        .form([("socket_id", "123.456"), ("channel_name", own(&fan).as_str())])
        .await
        .assert_ok()
        .json();
    assert!(grant["auth"].as_str().unwrap().starts_with("koma-test-key:"));

    app.post("/broadcasting/auth")
        .acting_as(&fan)
        .form([("socket_id", "123.456"), ("channel_name", own(&other).as_str())])
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn guests_and_unknown_channels_get_nothing(app: Application) {
    let fan = User::factory().create().await.unwrap();

    app.post("/broadcasting/auth")
        .form([("socket_id", "123.456"), ("channel_name", own(&fan).as_str())])
        .await
        .assert_forbidden();
    for channel in [
        "private-users",
        "private-everyone",
        "private-encrypted-users.1",
        "users.1",
    ] {
        app.post("/broadcasting/auth")
            .acting_as(&fan)
            .form([("socket_id", "123.456"), ("channel_name", channel)])
            .await
            .assert_forbidden();
    }
}

#[laravel::test]
async fn the_app_signs_subscriptions_with_its_token(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    app.post("/api/v1/broadcasting/auth")
        .token(&token)
        .json(json!({ "socket_id": "123.456", "channel_name": own(&fan) }))
        .await
        .assert_ok();
    app.post("/api/v1/broadcasting/auth")
        .token(&token)
        .json(json!({ "socket_id": "123.456", "channel_name": own(&other) }))
        .await
        .assert_forbidden();
    app.post("/api/v1/broadcasting/auth")
        .json(json!({ "socket_id": "123.456", "channel_name": own(&fan) }))
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn clients_are_told_realtime_is_off_while_nothing_is_published(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    app.get("/api/v1/realtime")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("realtime", json!(null))
        .assert_json_path("channel", own(&fan));
    app.get("/home")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("realtime", json!(null));
}

/// Production today: no realtime service, so the `reverb` connection has no key or secret.
fn without_realtime_credentials() -> Application {
    app::testing::configure()
        .with_envs([("REVERB_APP_KEY", ""), ("REVERB_APP_SECRET", "")])
        .create()
}

#[laravel::test(app = without_realtime_credentials)]
async fn without_credentials_both_doors_refuse_rather_than_fail(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    // A clean refusal, not a 500 and never a grant signed with an empty secret: the page's
    // `authorize` throws on it, `useSubscribed` stays false and the page keeps polling.
    app.post("/broadcasting/auth")
        .acting_as(&fan)
        .form([("socket_id", "123.456"), ("channel_name", own(&fan).as_str())])
        .await
        .assert_forbidden();
    app.post("/api/v1/broadcasting/auth")
        .token(&token)
        .json(json!({ "socket_id": "123.456", "channel_name": own(&fan) }))
        .await
        .assert_forbidden();
    app.get("/api/v1/realtime")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("realtime", json!(null));
}

#[laravel::test]
async fn grants_have_their_own_bucket_on_both_doors(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    for _ in 0..30 {
        app.post("/broadcasting/auth")
            .acting_as(&fan)
            .form([("socket_id", "123.456"), ("channel_name", own(&fan).as_str())])
            .await
            .assert_ok();
    }
    app.post("/broadcasting/auth")
        .acting_as(&fan)
        .form([("socket_id", "123.456"), ("channel_name", own(&fan).as_str())])
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
    // The bucket counts per fan, whichever door asks.
    app.post("/api/v1/broadcasting/auth")
        .token(&token)
        .json(json!({ "socket_id": "123.456", "channel_name": own(&fan) }))
        .await
        .assert_status(429);
}

#[test]
fn the_client_settings_fall_back_to_the_publishing_address() {
    use app::config::realtime::Realtime;

    let mut config = Realtime {
        connection: "reverb".into(),
        key: Some("key".into()),
        reverb_host: "127.0.0.1".into(),
        reverb_port: 8080,
        reverb_scheme: "http".into(),
        host: None,
        port: None,
        scheme: None,
        path: None,
    };
    let local = config.client().unwrap();
    assert_eq!(local.origin(), "ws://127.0.0.1:8080");

    // Reverb on loopback behind a proxy, or a hosted service: only the client's address changes.
    config.host = Some("ws-mt1.pusher.com".into());
    config.port = Some(443);
    config.scheme = Some("https".into());
    config.path = Some("/socket/".into());
    let hosted = config.client().unwrap();
    assert_eq!(hosted.origin(), "wss://ws-mt1.pusher.com:443");
    assert_eq!(hosted.path, "/socket");

    config.connection = "log".into();
    assert_eq!(config.client(), None);
}
