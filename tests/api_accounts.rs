//! Joining, verifying, the welcome steps and password resets over `/api/v1`. A code comes before
//! any token, no answer says whether an email has an account, and `setup` tokens keep an account
//! that hasn't finished the welcome steps away from everything else.

mod support;

use app::actions::tokens;
use app::actions::verification::{self, Verified};
use app::mail::{AddressInUse, EmailChanged, VerificationCode};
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
    })
}

fn last_code(mail: &laravel::mail::MailFake) -> String {
    mail.sent::<VerificationCode>().last().unwrap().mailable().code.clone()
}

async fn tokens_of(email: &str) -> i64 {
    db::query!(
        "SELECT count(*) FROM api_tokens JOIN users ON users.id = api_tokens.user_id WHERE users.email = {email}"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap_or(0)
}

#[laravel::test]
async fn joining_from_the_app_sends_a_code_and_no_token(app: Application) {
    let mail = mail::fake();

    let response = app
        .post("/api/v1/accounts")
        .json(joining("Haru.T", "Haru@Example.test"))
        .await;
    response.assert_status(202);
    assert!(response.json().get("token").is_none());
    mail.assert_sent_where::<VerificationCode>(|sent| sent.has_to("haru@example.test"));
    assert_eq!(tokens_of("haru@example.test").await, 0);

    let fan = User::first_where(User::email.eq("haru@example.test"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fan.handle, "haru.t");
    assert!(fan.email_verified_at.is_none());
}

#[laravel::test]
async fn joining_with_a_taken_email_answers_the_same_and_tells_its_owner(app: Application) {
    let mail = mail::fake();
    let owner = create!(User::factory() { email: "mine@example.test" }).await.unwrap();
    let before = User::query().count().await.unwrap();

    let free = app
        .post("/api/v1/accounts")
        .json(joining("first_fan", "free@example.test"))
        .await;
    let taken = app
        .post("/api/v1/accounts")
        .json(joining("second_fan", "Mine@Example.test"))
        .await;

    free.assert_status(202);
    taken.assert_status(202);
    assert_eq!(free.json(), taken.json());
    mail.assert_sent_where::<AddressInUse>(|sent| sent.has_to("mine@example.test"));
    assert!(
        !mail
            .sent::<VerificationCode>()
            .iter()
            .any(|sent| sent.has_to("mine@example.test"))
    );
    assert_eq!(User::query().count().await.unwrap(), before + 1);
    let owner = User::find(owner.id).await.unwrap().unwrap();
    assert_ne!(owner.handle, "second_fan");
}

#[laravel::test]
async fn joining_from_the_app_follows_the_website_rules(app: Application) {
    let _mail = mail::fake();
    let taken = User::factory().create().await.unwrap();

    // Handles are public, so a taken one is said so.
    app.post("/api/v1/accounts")
        .json(joining(&taken.handle, "new@example.test"))
        .await
        .assert_invalid(&["handle"]);
    app.post("/api/v1/accounts")
        .json(json!({ "name": "A", "handle": "fresh_handle", "email": "a@example.test", "password": PASSWORD, "password_confirmation": "different" }))
        .await
        .assert_invalid(&["password"]);
    app.post("/api/v1/accounts")
        .json(joining("fresh_handle", "not an email"))
        .await
        .assert_invalid(&["email"]);
}

#[laravel::test]
async fn the_code_gives_a_setup_token_and_the_interests_trade_it_for_a_full_one(app: Application) {
    let mail = mail::fake();
    app.post("/api/v1/accounts")
        .json(joining("rin", "rin@example.test"))
        .await
        .assert_status(202);
    let code = last_code(&mail);

    let wrong = app
        .post("/api/v1/accounts/verification")
        .json(json!({ "email": "rin@example.test", "code": "000000" }))
        .await;
    wrong.assert_invalid(&["code"]);
    let unknown = app
        .post("/api/v1/accounts/verification")
        .json(json!({ "email": "nobody@example.test", "code": code }))
        .await;
    assert_eq!(wrong.json(), unknown.json());

    let verified = app
        .post("/api/v1/accounts/verification")
        .json(json!({ "email": "rin@example.test", "code": code, "device_name": "Rin's iPhone" }))
        .await;
    verified
        .assert_ok()
        .assert_json_path("setup.step", "welcome")
        .assert_json_path("user.handle", "rin");
    let setup_token = verified.json()["token"].as_str().unwrap().to_owned();
    let scope = db::query!("SELECT scope FROM api_tokens WHERE name = 'Rin''s iPhone'")
        .scalar::<String>()
        .await
        .unwrap();
    assert_eq!(scope.as_deref(), Some("setup"));

    // A code works once.
    app.post("/api/v1/accounts/verification")
        .json(json!({ "email": "rin@example.test", "code": code }))
        .await
        .assert_invalid(&["code"]);

    // Verified but not through the welcome steps: still no full access.
    app.get("/api/v1/me").token(&setup_token).await.assert_status(401);
    app.get("/api/v1/discover").token(&setup_token).await.assert_status(401);
    app.post("/api/v1/posts")
        .token(&setup_token)
        .json(json!({ "body": "First!" }))
        .await
        .assert_status(401);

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
}

#[laravel::test]
async fn a_setup_token_opens_nothing_else_once_the_account_is_set_up_elsewhere(app: Application) {
    // Two phones on an account that is verified but still in the welcome steps.
    let fan = User::factory().not_onboarded().create().await.unwrap();
    let second_phone = tokens::issue(&fan, "second phone").await.unwrap();
    let fan_id = fan.id;

    // The first phone finishes the welcome steps; the account is now set up.
    db::query!("UPDATE users SET onboarded_at = now() WHERE id = {fan_id}")
        .update()
        .await
        .unwrap();

    // Only the token's scope stands between the second phone and everything else.
    app.get("/api/v1/me").token(&second_phone).await.assert_status(401);

    // It trades its setup token for a full one through the setup endpoints.
    let traded = app
        .post("/api/v1/me/verification")
        .token(&second_phone)
        .json(json!({ "code": "000000" }))
        .await;
    traded.assert_ok().assert_json_path("setup.step", "done");
    let full = traded.json()["token"].as_str().unwrap().to_owned();
    app.get("/api/v1/me").token(&full).await.assert_ok();
    app.get("/api/v1/me/setup")
        .token(&second_phone)
        .await
        .assert_status(401);
}

#[laravel::test]
async fn the_welcome_steps_wait_for_a_verified_email(app: Application) {
    // An account from before a code came first may still hold a token while unverified.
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
async fn the_setup_endpoints_need_a_token_and_a_setup_token_can_sign_itself_out(app: Application) {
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

    let fan = User::factory().not_onboarded().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    app.delete("/api/v1/tokens/current")
        .token(&token)
        .await
        .assert_status(204);
    app.get("/api/v1/me/setup").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn a_new_code_makes_the_last_one_stop_working(app: Application) {
    let mail = mail::fake();
    app.post("/api/v1/accounts")
        .json(joining("sora", "sora@example.test"))
        .await
        .assert_status(202);
    let first = last_code(&mail);

    let known = app
        .post("/api/v1/accounts/verification/resend")
        .json(json!({ "email": "sora@example.test" }))
        .await;
    let unknown = app
        .post("/api/v1/accounts/verification/resend")
        .json(json!({ "email": "nobody@example.test" }))
        .await;
    known.assert_status(202);
    assert_eq!(known.json(), unknown.json());
    mail.assert_sent_times::<VerificationCode>(2);
    let second = last_code(&mail);

    if first != second {
        app.post("/api/v1/accounts/verification")
            .json(json!({ "email": "sora@example.test", "code": first }))
            .await
            .assert_invalid(&["code"]);
    }
    app.post("/api/v1/accounts/verification")
        .json(json!({ "email": "sora@example.test", "code": second }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn an_account_is_sent_ten_codes_a_day_at_most(_app: Application) {
    let mail = mail::fake();
    let fan = User::factory().unverified().create().await.unwrap();

    for _ in 0..(verification::SENDS_PER_DAY + 3) {
        verification::send_code(&fan).await.unwrap();
    }

    mail.assert_sent_times::<VerificationCode>(verification::SENDS_PER_DAY as usize);
}

#[laravel::test]
async fn a_setup_token_ends_after_a_day_and_use_does_not_extend_it(app: Application) {
    let fan = User::factory().not_onboarded().create().await.unwrap();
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
    let fan = User::factory().not_onboarded().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let fan_id = fan.id;

    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {fan_id}")
        .update()
        .await
        .unwrap();
    app.get("/api/v1/me/setup").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn signing_in_before_verifying_gives_no_token_and_a_new_code(app: Application) {
    let mail = mail::fake();
    create!(User::factory().unverified() { email: "new@example.test", password: PASSWORD })
        .await
        .unwrap();

    let response = app
        .post("/api/v1/tokens")
        .json(json!({ "email": "new@example.test", "password": PASSWORD, "device_name": "Phone" }))
        .await;
    response.assert_status(403).assert_json_path("setup.step", "verify");
    assert!(response.json().get("token").is_none());
    assert_eq!(tokens_of("new@example.test").await, 0);
    mail.assert_sent_where::<VerificationCode>(|sent| sent.has_to("new@example.test"));

    // A wrong password still says only that the credentials don't match.
    app.post("/api/v1/tokens")
        .json(json!({ "email": "new@example.test", "password": "wrong", "device_name": "Phone" }))
        .await
        .assert_invalid(&["email"]);
}

#[laravel::test]
async fn a_verification_code_dies_after_five_wrong_guesses(_app: Application) {
    let mail = mail::fake();
    let mut fan = User::factory().unverified().create().await.unwrap();

    verification::send_code(&fan).await.unwrap();
    let code = last_code(&mail);
    let wrong = if code == "111111" { "222222" } else { "111111" };
    for _ in 0..5 {
        assert_eq!(verification::confirm(&mut fan, wrong).await.unwrap(), Verified::Wrong);
    }
    assert_eq!(verification::confirm(&mut fan, &code).await.unwrap(), Verified::Wrong);

    // A new code starts a new count.
    verification::send_code(&fan).await.unwrap();
    let code = last_code(&mail);
    assert_eq!(verification::confirm(&mut fan, &code).await.unwrap(), Verified::Done);
}

#[laravel::test]
async fn changing_email_from_the_app_waits_for_the_new_code_and_signs_other_devices_out(app: Application) {
    let mail = mail::fake();
    let fan = create!(User::factory() { email: "old@example.test", password: PASSWORD })
        .await
        .unwrap();
    let other = User::factory().create().await.unwrap();
    let token = tokens::issue(&fan, "this phone").await.unwrap();
    let other_phone = tokens::issue(&fan, "other phone").await.unwrap();

    app.put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": "new@example.test", "password": "wrong" }))
        .await
        .assert_invalid(&["password"]);

    // An address with an account answers like any other; its owner is told, and no code is sent.
    let taken = app
        .put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": other.email, "password": PASSWORD }))
        .await;
    taken
        .assert_ok()
        .assert_json_path("pending_email", other.email.as_str());
    mail.assert_sent_where::<AddressInUse>(|sent| sent.has_to(&other.email));
    assert!(
        !mail
            .sent::<VerificationCode>()
            .iter()
            .any(|sent| sent.has_to(&other.email))
    );

    let asked = app
        .put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": "New@Example.test", "password": PASSWORD }))
        .await;
    asked
        .assert_ok()
        .assert_json_path("email", "old@example.test")
        .assert_json_path("pending_email", "new@example.test")
        .assert_json_path("setup.step", "done");
    mail.assert_sent_where::<EmailChanged>(|sent| {
        sent.has_to("old@example.test") && sent.mailable().masked == "n•••@example.test"
    });
    let code = last_code(&mail);

    // The other phone is signed out; this one stays signed in, on the old address for now.
    app.get("/api/v1/me").token(&other_phone).await.assert_status(401);
    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("me.email", "old@example.test");

    app.post("/api/v1/me/verification")
        .token(&token)
        .json(json!({ "code": code }))
        .await
        .assert_ok()
        .assert_json_path("email", "new@example.test");
    let fan = User::find(fan.id).await.unwrap().unwrap();
    assert_eq!(fan.email, "new@example.test");
    assert!(fan.pending_email.is_none());
    assert!(fan.email_verified_at.is_some());
}

#[laravel::test]
async fn a_code_sent_to_one_address_never_verifies_another(app: Application) {
    let mail = mail::fake();
    let fan = create!(User::factory() { email: "mine@example.test", password: PASSWORD })
        .await
        .unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.put("/api/v1/me/email")
        .token(&token)
        .json(json!({ "email": "first@example.test", "password": PASSWORD }))
        .await
        .assert_ok();
    let first = last_code(&mail);

    // A second request raced the first: its row write landed last, so the row asks for another
    // address while the code in hand went to the first one. That code moves the account nowhere.
    let fan_id = fan.id;
    db::query!("UPDATE users SET pending_email = 'second@example.test' WHERE id = {fan_id}")
        .update()
        .await
        .unwrap();
    let mut fan = User::find(fan_id).await.unwrap().unwrap();
    assert_eq!(verification::confirm(&mut fan, &first).await.unwrap(), Verified::Wrong);
    let fan = User::find(fan_id).await.unwrap().unwrap();
    assert_eq!(fan.email, "mine@example.test");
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
async fn too_many_reset_requests_get_429_with_retry_after(app: Application) {
    let _mail = mail::fake();

    for _ in 0..4 {
        app.post("/api/v1/password-reset-links")
            .json(json!({ "email": "someone@example.test" }))
            .await
            .assert_status(202);
    }
    app.post("/api/v1/password-reset-links")
        .json(json!({ "email": "someone@example.test" }))
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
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

#[laravel::test]
async fn a_reset_proves_the_address_of_an_account_nobody_verified(app: Application) {
    // Someone joined with this address and never verified it; its real owner resets the password.
    let mail = mail::fake();
    let fan = create!(User::factory().unverified() { email: "squatted@example.test" })
        .await
        .unwrap();

    app.post("/api/v1/password-reset-links")
        .json(json!({ "email": "squatted@example.test" }))
        .await
        .assert_status(202);
    let reset = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();
    app.post("/api/v1/password-resets")
        .json(json!({ "token": reset, "email": "squatted@example.test", "password": "the owner's passphrase", "password_confirmation": "the owner's passphrase" }))
        .await
        .assert_ok();

    let fan = User::find(fan.id).await.unwrap().unwrap();
    assert!(fan.email_verified_at.is_some());
}
