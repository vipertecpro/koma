mod support;

use app::mail::{AddressInUse, VerificationCode};
use app::models::User;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn joining_form(email: &str) -> [(&str, &str); 5] {
    [
        ("name", "Haru Tanaka"),
        ("handle", "Haru.T"),
        ("email", email),
        ("password", "correct horse battery"),
        ("password_confirmation", "correct horse battery"),
    ]
}

#[laravel::test]
async fn joining_emails_a_code_and_signs_in_only_once_it_comes_back(app: Application) {
    let mail = mail::fake();

    let joined = app.post("/join").form(joining_form("Haru@Example.test")).await;
    joined.assert_redirect_to("/join/verify");

    let user = User::first_where(User::email.eq("haru@example.test"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.handle, "haru.t");
    assert!(user.email_verified_at.is_none());
    mail.assert_sent_where::<VerificationCode>(|sent| {
        sent.has_to("haru@example.test") && sent.mailable().code.len() == 6
    });
    let code = mail.sent::<VerificationCode>().last().unwrap().mailable().code.clone();

    let page = app.get("/join/verify").with_cookies_from(&joined).await;
    assert_eq!(
        page.assert_inertia().prop("email").and_then(|email| email.as_str()),
        Some("haru@example.test")
    );
    app.post("/join/verify")
        .with_cookies_from(&joined)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);
    app.post("/join/verify")
        .with_cookies_from(&joined)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/welcome");

    let user = User::find(user.id).await.unwrap().unwrap();
    assert!(user.email_verified_at.is_some());
}

#[laravel::test]
async fn joining_with_a_taken_email_looks_the_same_and_tells_its_owner(app: Application) {
    let mail = mail::fake();
    create!(User::factory() { email: "haru@example.test" }).await.unwrap();

    app.post("/join")
        .form(joining_form("Haru@Example.test"))
        .await
        .assert_redirect_to("/join/verify");

    mail.assert_sent_where::<AddressInUse>(|sent| sent.has_to("haru@example.test"));
    mail.assert_not_sent::<VerificationCode>();
    assert!(User::first_where(User::handle.eq("haru.t")).await.unwrap().is_none());
}

#[laravel::test]
async fn handles_must_be_unique_and_well_formed(app: Application) {
    User::factory().create().await.unwrap();
    let taken = User::query().first().await.unwrap().unwrap().handle;

    app.post("/join")
        .form([
            ("name", "A"),
            ("handle", taken.as_str()),
            ("email", "a@example.test"),
            ("password", "correct horse battery"),
            ("password_confirmation", "correct horse battery"),
        ])
        .await
        .assert_invalid(&["handle"]);

    app.post("/join")
        .form([
            ("name", "A"),
            ("handle", "no spaces!"),
            ("email", "b@example.test"),
            ("password", "correct horse battery"),
            ("password_confirmation", "correct horse battery"),
        ])
        .await
        .assert_invalid(&["handle"]);
}

#[laravel::test]
async fn the_emailed_code_verifies_the_address(app: Application) {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await.unwrap();

    let sent = app.post("/verify/resend").acting_as(&user).await;
    sent.assert_redirect();
    let code = mail.sent::<VerificationCode>().last().unwrap().mailable().code.clone();

    app.post("/verify")
        .acting_as(&user)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);
    app.post("/verify")
        .acting_as(&user)
        .form([("code", code.as_str())])
        .await
        .assert_redirect();

    let user = User::find(user.id).await.unwrap().unwrap();
    assert!(user.email_verified_at.is_some());
}

#[laravel::test]
async fn people_log_in_with_their_email_and_password(app: Application) {
    let user = create!(User::factory() { email: "yui@example.test", password: "correct horse battery" })
        .await
        .unwrap();

    app.post("/login")
        .form([("email", "YUI@example.test"), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.post("/login")
        .form([("email", "yui@example.test"), ("password", "correct horse battery")])
        .await
        .assert_redirect_to("/home")
        .assert_authenticated_as(&user);
}

#[laravel::test]
async fn banned_and_suspended_people_cannot_log_in(app: Application) {
    let mut banned = create!(User::factory() { email: "ban@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    let mut suspended = create!(User::factory() { email: "sus@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    update!(suspended {
        suspended_until: laravel::now().timestamp() + 48.hours()
    })
    .await
    .unwrap();

    for email in ["ban@example.test", "sus@example.test"] {
        app.post("/login")
            .form([("email", email), ("password", "correct horse battery")])
            .await
            .assert_invalid(&["email"])
            .assert_guest();
    }
}

#[laravel::test]
async fn two_step_sign_in_asks_for_the_authenticator_code(app: Application) {
    let mut user = create!(User::factory() { email: "rin@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    let secret = support::enable_two_factor(&mut user, &["aaaaa-bbbbb"]).await;

    let login = app
        .post("/login")
        .form([("email", "rin@example.test"), ("password", "correct horse battery")])
        .await;
    login.assert_redirect_to("/login/two-step").assert_guest();

    app.post("/login/two-step")
        .with_cookies_from(&login)
        .form([("code", "123456")])
        .await
        .assert_invalid(&["code"]);

    let code = support::code_now(&secret, "rin@example.test");
    app.post("/login/two-step")
        .with_cookies_from(&login)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/home")
        .assert_authenticated_as(&user);

    // The same code, seen over a shoulder, doesn't work a second time.
    let again = app
        .post("/login")
        .form([("email", "rin@example.test"), ("password", "correct horse battery")])
        .await;
    app.post("/login/two-step")
        .with_cookies_from(&again)
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"]);
}

#[laravel::test]
async fn twenty_wrong_codes_lock_two_step_sign_in_from_any_address(app: Application) {
    let mut user = create!(User::factory() { email: "kei@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    let secret = support::enable_two_factor(&mut user, &["aaaaa-bbbbb"]).await;
    let login = app
        .post("/login")
        .form([("email", "kei@example.test"), ("password", "correct horse battery")])
        .await;

    // Five guesses a minute stays under the per-address limit; the account's own limit still
    // adds them up.
    for _ in 0..4 {
        for _ in 0..5 {
            app.post("/login/two-step")
                .with_cookies_from(&login)
                .form([("code", "000000")])
                .await
                .assert_invalid(&["code"]);
        }
        app.travel(61.seconds());
    }

    // The right code is refused too while the account is locked.
    let code = support::code_now(&secret, "kei@example.test");
    app.post("/login/two-step")
        .with_cookies_from(&login)
        .form([("code", code.as_str())])
        .await
        .assert_status(429);
}

#[laravel::test]
async fn a_recovery_code_works_exactly_once(app: Application) {
    let mut user = create!(User::factory() { email: "ren@example.test", password: "correct horse battery" })
        .await
        .unwrap();
    support::enable_two_factor(&mut user, &["aaaaa-bbbbb", "ccccc-ddddd"]).await;

    for (attempt, expect_success) in [(1, true), (2, false)] {
        let login = app
            .post("/login")
            .form([("email", "ren@example.test"), ("password", "correct horse battery")])
            .await;

        let response = app
            .post("/login/two-step")
            .with_cookies_from(&login)
            .form([("recovery_code", "AAAAA-BBBBB")])
            .await;

        match expect_success {
            true => response.assert_authenticated_as(&user),
            false => response.assert_invalid(&["code"]),
        };
        let _ = attempt;
    }
}

#[laravel::test]
async fn people_who_have_not_finished_joining_are_sent_to_the_right_step(app: Application) {
    let unverified = User::factory().unverified().create().await.unwrap();
    let new = User::factory().not_onboarded().create().await.unwrap();

    app.get("/home")
        .acting_as(&unverified)
        .await
        .assert_redirect_to("/verify");
    app.get("/home").acting_as(&new).await.assert_redirect_to("/welcome");

    app.post("/welcome/interests")
        .acting_as(&new)
        .json(json!({ "genres": ["Mecha", "Not a genre"] }))
        .await
        .assert_redirect_to("/home");

    let new = User::find(new.id).await.unwrap().unwrap();
    assert!(new.onboarded_at.is_some());
    assert_eq!(new.favourite_genres.0, vec!["Mecha".to_string()]);
}

#[laravel::test]
async fn redirects_stay_on_https_behind_a_local_proxy_only(app: Application) {
    let user = User::factory().create().await.unwrap();
    let login = [("email", user.email.as_str()), ("password", "password")];

    let proxied = app
        .post("/login")
        .with_ip([127, 0, 0, 1])
        .header("X-Forwarded-Proto", "https")
        .header("X-Forwarded-Host", "koma.test")
        .form(login)
        .await;
    let location = proxied.header("location").unwrap_or_default().to_owned();
    assert!(location.starts_with("https://"), "redirected to {location}");

    let spoofed = app
        .post("/login")
        .with_ip([203, 0, 113, 7])
        .header("X-Forwarded-Proto", "https")
        .header("X-Forwarded-Host", "evil.test")
        .form(login)
        .await;
    let location = spoofed.header("location").unwrap_or_default().to_owned();
    assert!(
        !location.contains("evil.test"),
        "trusted a remote client's headers: {location}"
    );
}
