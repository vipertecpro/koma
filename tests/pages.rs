use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_landing_page_counts_the_fans_who_joined(app: Application) {
    User::factory().count(3).create().await.unwrap();

    app.get("/")
        .await
        .assert_ok()
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_inertia()
        .component("Landing")
        .equals("fans", 3)
        .equals("name", "Koma");
}

#[laravel::test]
async fn the_design_system_page_renders(app: Application) {
    app.get("/design")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Design")
        .equals("version", env!("CARGO_PKG_VERSION"));
}

#[laravel::test]
async fn unknown_pages_are_not_found(app: Application) {
    app.get("/no-such-panel").await.assert_not_found();
}

#[laravel::test]
async fn pages_run_only_scripts_carrying_this_response_nonce(app: Application) {
    let response = app.get("/").await;
    let policy = response.header("content-security-policy").unwrap().to_owned();
    let nonce = policy
        .split("'nonce-")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .unwrap();

    assert_eq!(nonce.len(), 32);
    assert!(policy.contains("frame-ancestors 'none'"));
    assert!(policy.contains("object-src 'none'"));
    assert!(response.text().contains(&format!("<script nonce=\"{nonce}\">")));
    response.assert_header_missing("strict-transport-security");

    let again = app.get("/").await;
    assert!(!again.header("content-security-policy").unwrap().contains(nonce));
}
