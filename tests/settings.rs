mod support;

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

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
