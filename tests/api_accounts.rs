//! Joining, verifying, the welcome steps and password resets over `/api/v1`, and the setup tokens
//! that keep an account without a verified email away from everything else.

mod support;

use app::actions::{tokens, verification};
use app::mail::{EmailChanged, VerificationCode};
use app::models::User;
use laravel::auth::ResetPasswordEmail;
use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "correct horse battery";

fn joining(handle: &str, email: &str) -> serde_json::Value {
    json!({
        "name": "Haru Tanaka",
        "handle": handle,
        "email": email,
        "password": PASSWORD,
        "password_confirmation": PASSWORD,
        "device_name": "Haru's Pixel",
    })
}

fn last_code(mail: &laravel::mail::MailFake) -> String {
    mail.sent::<VerificationCode>().last().unwrap().mailable().code.clone()
}

#[laravel::test]
async fn joining_from_the_app_gives_a_setup_token_and_nothing_more(app: Application) {
    let mail = mail::fake();

    let response = app
        .post("/api/v1/accounts")
        .json(joining("Haru.T", "Haru@Example.test"))
        .await;
    response
        .assert_status(201)
        .assert_json_path("user.handle", "haru.t")
        .assert_json_path("setup.step", "verify");
    let token = response.json()["token"].as_str().unwrap().to_owned();
    mail.assert_sent_where::<VerificationCode>(|sent| sent.has_to("haru@example.test"));

    let scope = db::query!("SELECT scope FROM api_tokens WHERE name = 'Haru''s Pixel'")
        .scalar::<String>()
        .await
        .unwrap();
    assert_eq!(scope.as_deref(), Some("setup"));

    app.get("/api/v1/me/setup").token(&token).await.assert_ok();
    app.get("/api/v1/me").token(&token).await.assert_status(401);
    app.get("/api/v1/discover").token(&token).await.assert_status(401);
    app.post("/api/v1/posts")
        .token(&token)
        .json(json!({ "body": "First!" }))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn joining_from_the_app_follows_the_website_rules(app: Application) {
    let _mail = mail::fake();
    let taken = User::factory().create().await.unwrap();

    app.post("/api/v1/accounts")
        .json(joining(&taken.handle, "new@example.test"))
        .await
        .assert_invalid(&["handle"]);
    app.post("/api/v1/accounts")
        .json(joining("fresh_handle", &taken.email))
        .await
        .assert_invalid(&["email"]);
    app.post("/api/v1/accounts")
        .json(json!({ "name": "A", "handle": "fresh_handle", "email": "a@example.test", "password": PASSWORD, "password_confirmation": "different" }))
        .await
        .assert_invalid(&["password"]);
}

#[laravel::test]
async fn the_code_then_the_interests_trade_the_setup_token_for_a_full_one(app: Application) {
    let mail = mail::fake();
    let response = app
        .post("/api/v1/accounts")
        .json(joining("rin", "rin@example.test"))
        .await;
    let setup_token = response.json()["token"].as_str().unwrap().to_owned();

    app.post("/api/v1/me/verification")
        .token(&setup_token)
        .json(json!({ "code": "000000" }))
        .await
        .assert_invalid(&["code"]);

    let verified = app
        .post("/api/v1/me/verification")
        .token(&setup_token)
        .json(json!({ "code": last_code(&mail) }))
        .await;
    verified.assert_ok().assert_json_path("setup.step", "welcome");
    assert!(verified.json()["token"].is_null());
    // Verified but not through the welcome steps: still no full access.
    app.get("/api/v1/me").token(&setup_token).await.assert_status(401);

    let finished = app
        .put("/api/v1/me/onboarding/interests")
        .token(&setup_token)
        .json(json!({ "genres": ["Shonen", "Not a genre"] }))
        .await;
    finished.assert_ok().assert_json_path("setup.step", "done");
    let full_token = finished.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/me/setup").token(&setup_token).await.assert_status(401);
    app.get("/api/v1/me")
        .token(&full_token)
        .await
        .assert_ok()
        .assert_json_path("profile.favourite_genres.0", "Shonen");
    let user = User::first_where(User::email.eq("rin@example.test"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.favourite_genres.0, vec!["Shonen".to_owned()]);
}

#[laravel::test]
async fn the_welcome_steps_wait_for_a_verified_email(app: Application) {
    let _mail = mail::fake();
    let fan = User::factory().unverified().not_onboarded().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.put("/api/v1/me/onboarding/interests")
        .token(&token)
        .json(json!({ "genres": ["Shonen"] }))
        .await
        .assert_invalid(&["code"]);
    app.post("/api/v1/me/onboarding/profile")
        .token(&token)
        .form([("name", "Bot"), ("handle", "bot_account")])
        .await
        .assert_invalid(&["code"]);

    let fan = User::find(fan.id).await.unwrap().unwrap();
    assert!(fan.onboarded_at.is_none());
    assert_ne!(fan.handle, "bot_account");
}

#[laravel::test]
async fn the_welcome_profile_step_saves_the_form(app: Application) {
    let fan = User::factory().not_onboarded().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.post("/api/v1/me/onboarding/profile")
        .token(&token)
        .form([("name", "Mio"), ("handle", "mio.sings"), ("bio", "Idol fan")])
        .await
        .assert_ok()
        .assert_json_path("profile.handle", "mio.sings");
}

#[laravel::test]
async fn the_setup_endpoints_need_a_token(app: Application) {
    app.get("/api/v1/me/setup").await.assert_status(401);
    app.post("/api/v1/me/verification")
        .json(json!({ "code": "123456" }))
        .await
        .assert_status(401);
    app.post("/api/v1/me/verification/resend").await.assert_status(401);
    app.put("/api/v1/me/onboarding/interests")
        .json(json!({ "genres": [] }))
        .await
        .assert_status(401);
    app.get("/api/v1/me/setup")
        .token("koma_not_a_real_token")
        .await
        .assert_status(401);
}

#[laravel::test]
async fn resending_the_code_replaces_the_last_one(app: Application) {
    let mail = mail::fake();
    let fan = User::factory().unverified().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.post("/api/v1/me/verification/resend")
        .token(&token)
        .await
        .assert_status(202);
    mail.assert_sent_times::<VerificationCode>(1);
}

#[laravel::test]
async fn a_setup_token_ends_after_a_day_and_use_does_not_extend_it(app: Application) {
    let fan = User::factory().unverified().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let fan_id = fan.id;

    app.get("/api/v1/me/setup").token(&token).await.assert_ok();
    let short = db::query!("SELECT expires_at < now() + interval '25 hours' FROM api_tokens WHERE user_id = {fan_id}")
        .scalar::<bool>()
        .await
        .unwrap();
    assert_eq!(short, Some(true));

    db::query!("UPDATE api_tokens SET expires_at = now() - interval '1 second' WHERE user_id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me/setup").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn a_suspended_account_setup_token_answers_nothing(app: Application) {
    let fan = User::factory().unverified().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let fan_id = fan.id;

    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me/setup").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn signing_in_before_verifying_gives_only_a_setup_token(app: Application) {
    create!(User::factory().unverified() { email: "new@example.test", password: PASSWORD })
        .await
        .unwrap();

    let response = app
        .post("/api/v1/tokens")
        .json(json!({ "email": "new@example.test", "password": PASSWORD, "device_name": "Phone" }))
        .await;
    response.assert_ok().assert_json_path("setup.step", "verify");
    let token = response.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/me").token(&token).await.assert_status(401);
    app.get("/api/v1/me/setup").token(&token).await.assert_ok();
}

#[laravel::test]
async fn a_verification_code_dies_after_five_wrong_guesses(_app: Application) {
    let mail = mail::fake();
    let mut fan = User::factory().unverified().create().await.unwrap();

    verification::send_code(&fan).await.unwrap();
    let code = last_code(&mail);
    let wrong = if code == "111111" { "222222" } else { "111111" };
    for _ in 0..5 {
        assert!(!verification::confirm(&mut fan, wrong).await.unwrap());
    }
    assert!(!verification::confirm(&mut fan, &code).await.unwrap());

    // A new code starts a new count.
    verification::send_code(&fan).await.unwrap();
    let code = last_code(&mail);
    assert!(verification::confirm(&mut fan, &code).await.unwrap());
}

#[laravel::test]
async fn changing_email_from_the_app_needs_the_password_and_a_new_code(app: Application) {
    let mail = mail::fake();
    let fan = create!(User::factory() { email: "old@example.test", password: PASSWORD })
        .await
        .unwrap();
    let other = User::factory().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": "new@example.test", "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);
    let taken = app
        .put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": other.email, "password": PASSWORD }))
        .await;
    taken.assert_invalid(&["email"]);

    app.put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": "New@Example.test", "password": PASSWORD }))
        .await
        .assert_ok()
        .assert_json_path("setup.step", "verify");
    mail.assert_sent_where::<EmailChanged>(|sent| {
        sent.has_to("old@example.test") && sent.mailable().masked == "n•••@example.test"
    });

    // Until the new address is proved, the phone reaches only the setup endpoints.
    app.get("/api/v1/me").token(&token).await.assert_status(401);
    app.post("/api/v1/me/verification")
        .token(&token)
        .json(json!({ "code": last_code(&mail) }))
        .await
        .assert_ok()
        .assert_json_path("setup.step", "done");
    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("me.email", "new@example.test");
}

#[laravel::test]
async fn a_reset_request_answers_the_same_for_any_email(app: Application) {
    let mail = mail::fake();
    let fan = User::factory().create().await.unwrap();

    let known = app
        .post("/api/v1/password-reset-links")
        .json(json!({ "email": fan.email }))
        .await;
    let unknown = app
        .post("/api/v1/password-reset-links")
        .json(json!({ "email": "nobody@example.test" }))
        .await;

    known.assert_status(202);
    unknown.assert_status(202);
    assert_eq!(known.json(), unknown.json());
    mail.assert_queued_times::<ResetPasswordEmail>(1);
}

#[laravel::test]
async fn a_reset_from_the_app_signs_every_phone_out(app: Application) {
    let mail = mail::fake();
    let fan = create!(User::factory() { email: "lost@example.test", password: PASSWORD })
        .await
        .unwrap();
    let old_token = tokens::issue(&fan, "stolen phone").await.unwrap();

    app.post("/api/v1/password-reset-links")
        .json(json!({ "email": "lost@example.test" }))
        .await
        .assert_status(202);
    let reset = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.post("/api/v1/password-resets")
        .json(json!({ "token": "not-the-token", "email": "lost@example.test", "password": "a brand new passphrase", "password_confirmation": "a brand new passphrase" }))
        .await
        .assert_invalid(&["email"]);
    app.post("/api/v1/password-resets")
        .json(json!({ "token": reset, "email": "lost@example.test", "password": "a brand new passphrase", "password_confirmation": "a brand new passphrase" }))
        .await
        .assert_ok();

    app.get("/api/v1/me").token(&old_token).await.assert_status(401);
    app.post("/api/v1/tokens")
        .json(json!({ "email": "lost@example.test", "password": "a brand new passphrase", "device_name": "New phone" }))
        .await
        .assert_ok();
}
