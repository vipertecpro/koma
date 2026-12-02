mod support;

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

#[laravel::test]
async fn the_mobile_app_tracks_a_series_and_sees_which_episodes_are_covered(app: Application) {
    let fan = app::models::User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = support::series_with_episodes(3, Some(1)).await;

    app.get("/api/v1/series").await.assert_status(401);
    app.get("/api/v1/series")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", series.slug.as_str());

    let path = format!("/api/v1/series/{}", series.slug);
    app.get(&path)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("covered", json!([1, 2, 3]));

    app.post(format!("{path}/episodes/2/watched"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("entry.progress", 2);
    app.get(&path)
        .token(&token)
        .await
        .assert_json_path("covered", json!([3]));

    app.put(format!("{path}/watchlist"))
        .token(&token)
        .json(json!({ "status": "binging" }))
        .await
        .assert_invalid(&["status"]);
}

#[laravel::test]
async fn the_app_home_has_where_the_fan_left_off(app: Application) {
    let fan = app::models::User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = support::series_with_episodes(12, Some(60)).await;

    app.get("/api/v1/discover").await.assert_status(401);

    app.put(format!("/api/v1/series/{}/watchlist", series.slug))
        .token(&token)
        .json(json!({ "status": "watching", "progress": 4 }))
        .await
        .assert_ok();

    app.get("/api/v1/discover")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("continuing.0.series.slug", series.slug.as_str())
        .assert_json_path("continuing.0.progress", 4)
        .assert_json_path("popular.0.slug", series.slug.as_str());
}

#[laravel::test]
async fn the_app_reads_a_character(app: Application) {
    let fan = app::models::User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = support::series_with_episodes(1, Some(60)).await;
    let character = support::cast_in(&[&series], 0).await;
    let path = format!("/api/v1/characters/{}", character.slug);

    app.get(&path).await.assert_status(401);
    app.get(&path)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("character.slug", character.slug.as_str())
        .assert_json_path("appearances.0.slug", series.slug.as_str());
    app.get(format!("/api/v1/series/{}", series.slug))
        .token(&token)
        .await
        .assert_json_path("cast.0.slug", character.slug.as_str());
}
