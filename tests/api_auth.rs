mod support;

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_mobile_app_trades_credentials_for_a_token(app: Application) {
    let user = create!(User::factory() { email: "app@example.test", password: "correct horse battery" })
        .await
        .unwrap();

    let response = app
        .post("/api/v1/tokens")
        .json(
            json!({ "email": "app@example.test", "password": "correct horse battery", "device_name": "Haru's iPhone" }),
        )
        .await;
    response.assert_ok();
    let token = response.json()["token"].as_str().unwrap().to_owned();
    assert!(token.starts_with("koma_"));

    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("me.handle", user.handle.as_str());

    app.delete("/api/v1/tokens/current")
        .token(&token)
        .await
        .assert_no_content();
    app.get("/api/v1/me").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn tokens_need_the_two_step_code_when_it_is_on(app: Application) {
    let mut user = create!(User::factory() { email: "safe@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    let secret = support::enable_two_factor(&mut user, &[]).await;

    app.post("/api/v1/tokens")
        .json(json!({ "email": "safe@example.test", "password": "correct horse battery", "device_name": "Pixel" }))
        .await
        .assert_invalid(&["code"]);

    let code = support::code_now(&secret, "safe@example.test");
    app.post("/api/v1/tokens")
        .json(json!({ "email": "safe@example.test", "password": "correct horse battery", "device_name": "Pixel", "code": code }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn following_works_over_the_api(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let artist = User::factory().create().await.unwrap();

    app.post(format!("/api/v1/users/{}/follow", artist.handle))
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_json(json!({ "following": true }));

    app.get(format!("/api/v1/users/{}/followers", artist.handle))
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_json_path("data.0.handle", fan.handle.as_str());

    app.get("/api/v1/me").await.assert_status(401);
}

#[laravel::test]
async fn a_phone_token_stops_working_when_the_fan_is_suspended(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    app.get("/api/v1/me").token(&token).await.assert_ok();

    // Even before the Desk revokes anything, a suspended fan's token answers nothing.
    let fan_id = fan.id;
    laravel::db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me").token(&token).await.assert_status(401);

    // The Desk's suspension signs every phone out too, so the token is gone when it ends.
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    app.post(format!("/desk/people/{}/suspension", fan.id))
        .acting_as(&moderator)
        .form([("days", "1"), ("reason", "Spoilers")])
        .await
        .assert_redirect();
    let left = laravel::db::query!("SELECT count(*) FROM api_tokens WHERE user_id = {fan_id}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(left, Some(0));
}

#[laravel::test]
async fn changing_the_password_signs_every_phone_out(app: Application) {
    let fan = create!(User::factory() { password: "correct horse battery" })
        .await
        .unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    app.put("/settings/password")
        .acting_as(&fan)
        .form([
            ("current_password", "correct horse battery"),
            ("password", "a brand new passphrase"),
            ("password_confirmation", "a brand new passphrase"),
        ])
        .await
        .assert_redirect();

    app.get("/api/v1/me").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn a_token_unused_for_ninety_days_expires_and_use_keeps_it_alive(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let fan_id = fan.id;

    laravel::db::query!("UPDATE api_tokens SET expires_at = now() + interval '1 day' WHERE user_id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me").token(&token).await.assert_ok();
    let renewed =
        laravel::db::query!("SELECT expires_at > now() + interval '89 days' FROM api_tokens WHERE user_id = {fan_id}")
            .scalar::<bool>()
            .await
            .unwrap();
    assert_eq!(renewed, Some(true));

    laravel::db::query!("UPDATE api_tokens SET expires_at = now() - interval '1 second' WHERE user_id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn an_account_that_never_verified_its_email_gets_no_full_token(app: Application) {
    create!(User::factory().unverified() { email: "new@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    create!(User::factory().not_onboarded() { email: "half@example.test", password: "correct horse battery" })
        .await
        .unwrap();

    // Unverified: no token at all.
    app.post("/api/v1/tokens")
        .json(json!({ "email": "new@example.test", "password": "correct horse battery", "device_name": "Bot" }))
        .await
        .assert_status(403);

    // Verified but still in the welcome steps: a setup token, which `/me` refuses.
    let response = app
        .post("/api/v1/tokens")
        .json(json!({ "email": "half@example.test", "password": "correct horse battery", "device_name": "Bot" }))
        .await;
    let token = response.json()["token"].as_str().unwrap().to_owned();
    app.get("/api/v1/me").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn a_token_issued_before_the_email_check_stops_working(app: Application) {
    let fan = User::factory().unverified().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "old phone").await.unwrap();

    app.get("/api/v1/me").token(&token).await.assert_status(401);
}
