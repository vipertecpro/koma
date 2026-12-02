use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_describes_itself_for_clients(app: Application) {
    app.get("/api/v1/meta").await.assert_ok().assert_json(json!({
        "app": "Koma",
        "api": "v1",
        "version": env!("CARGO_PKG_VERSION"),
        "laravel_rust": laravel::VERSION,
    }));
}

#[laravel::test]
async fn the_health_check_proves_the_database_answers(app: Application) {
    app.get("/api/v1/health")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok", "database": "ok" }));
}
