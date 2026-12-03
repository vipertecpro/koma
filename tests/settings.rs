mod support;

use app::actions::tokens;
use app::mail::{EmailChanged, VerificationCode};
use app::models::User;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_email_waits_for_its_code_and_signs_every_other_device_out(app: Application) {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "old@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    let phone = tokens::issue(&user, "phone").await.unwrap();

    app.put("/settings/email")
        .acting_as(&user)
        .form([("email", "new@example.test"), ("password", "correct horse battery")])
        .await
        .assert_redirect_to("/verify");

    let waiting = User::find(user.id).await.unwrap().unwrap();
    assert_eq!(waiting.email, "old@example.test");
    assert_eq!(waiting.pending_email.as_deref(), Some("new@example.test"));
    assert!(waiting.email_verified_at.is_some());
    mail.assert_sent_where::<EmailChanged>(|sent| sent.has_to("old@example.test"));
    mail.assert_sent_where::<VerificationCode>(|sent| sent.has_to("new@example.test"));
    app.get("/api/v1/me").token(&phone).await.assert_status(401);

    let code = mail.sent::<VerificationCode>().last().unwrap().mailable().code.clone();
    app.post("/verify")
        .acting_as(&waiting)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/settings/account");

    let moved = User::find(user.id).await.unwrap().unwrap();
    assert_eq!(moved.email, "new@example.test");
    assert!(moved.pending_email.is_none());
}

#[laravel::test]
async fn changing_the_password_needs_the_current_one(app: Application) {
    let user = create!(User::factory() { password: "correct horse battery" })
        .await
        .unwrap();

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "wrong"),
            ("password", "a brand new passphrase"),
            ("password_confirmation", "a brand new passphrase"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "correct horse battery"),
            ("password", "a brand new passphrase"),
            ("password_confirmation", "a brand new passphrase"),
        ])
        .await
        .assert_redirect();
}

#[laravel::test]
async fn two_step_sign_in_turns_on_only_with_a_working_code(app: Application) {
    let user = create!(User::factory() { password: "correct horse battery" })
        .await
        .unwrap();

    let started = app
        .post("/settings/two-factor")
        .acting_as(&user)
        .form([("password", "correct horse battery")])
        .await;
    started.assert_redirect();

    let page = app
        .get("/settings/security")
        .acting_as(&user)
        .with_cookies_from(&started)
        .await;
    let secret = page
        .assert_inertia()
        .prop("setup.secret")
        .and_then(|value| value.as_str())
        .unwrap()
        .to_owned();

    // Another browser session of the same account sees no secret and can't confirm one.
    let elsewhere = app.get("/settings/security").acting_as(&user).await;
    assert!(
        elsewhere
            .assert_inertia()
            .prop("setup")
            .is_none_or(serde_json::Value::is_null)
    );
    app.post("/settings/two-factor/confirm")
        .acting_as(&user)
        .form([("code", support::code_now(&secret, &user.email).as_str())])
        .await
        .assert_redirect();
    assert!(!User::find(user.id).await.unwrap().unwrap().has_two_factor());

    app.post("/settings/two-factor/confirm")
        .acting_as(&user)
        .with_cookies_from(&started)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    let code = support::code_now(&secret, &user.email);
    app.post("/settings/two-factor/confirm")
        .acting_as(&user)
        .with_cookies_from(&started)
        .form([("code", code.as_str())])
        .await
        .assert_redirect();

    assert!(User::find(user.id).await.unwrap().unwrap().has_two_factor());
}
