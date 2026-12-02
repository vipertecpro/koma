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
