mod support;

use app::models::{Place, Series, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use support::{grant, series_with_episodes};

async fn watchers(series: &Series) -> i64 {
    Series::find(series.id).await.unwrap().unwrap().watchers_count
}

#[laravel::test]
async fn anyone_can_browse_the_catalogue(app: Application) {
    let series = series_with_episodes(3, Some(60)).await;

    app.get("/series")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Series/Index")
        .equals("series.0.slug", series.slug.as_str());

    app.get(format!("/series/{}", series.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Series/Show")
        .equals("episodes.2.number", 3);

    // Out-of-range filters fall back to their defaults, so a deep page or a huge search can't
    // make the database scan the whole catalogue.
    app.get("/series?page=100000").await.assert_inertia().equals("page", 1);
    app.get(format!("/series?q={}", "a".repeat(101)))
        .await
        .assert_inertia()
        .equals("filters.q", "")
        .equals("series.0.slug", series.slug.as_str());

    app.get("/series/no-such-series").await.assert_not_found();
    app.get(format!("/series/{}/ep/9", series.slug))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn adding_and_removing_moves_the_watcher_count_once(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(12, Some(60)).await;
    let path = format!("/series/{}/watchlist", series.slug);
    let entry = [("status", "watching"), ("progress", "3")];

    app.put(&path).acting_as(&fan).form(entry).await.assert_redirect();
    app.put(&path).acting_as(&fan).form(entry).await.assert_redirect();
    assert_eq!(watchers(&series).await, 1);

    app.delete(&path).acting_as(&fan).await.assert_redirect();
    app.delete(&path).acting_as(&fan).await.assert_redirect();
    assert_eq!(watchers(&series).await, 0);
}

#[laravel::test]
async fn progress_is_clamped_and_finishing_completes_the_series(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(12, Some(60)).await;

    app.put(format!("/series/{}/watchlist", series.slug))
        .acting_as(&fan)
        .form([("status", "watching"), ("progress", "40")])
        .await
        .assert_redirect();

    let (user_id, series_id) = (fan.id, series.id);
    let row = db::query!(
        "SELECT status, progress FROM watchlist_entries WHERE user_id = {user_id} AND series_id = {series_id}"
    )
    .select()
    .await
    .unwrap();
    assert_eq!(row[0].try_get::<String>(0).unwrap(), "completed");
    assert_eq!(row[0].try_get::<i32>(1).unwrap(), 12);
}

#[laravel::test]
async fn unknown_statuses_and_scores_are_rejected(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(2, Some(60)).await;
    let path = format!("/series/{}/watchlist", series.slug);

    app.put(&path)
        .acting_as(&fan)
        .form([("status", "binging"), ("progress", "1")])
        .await
        .assert_invalid(&["status"]);
    app.put(&path)
        .acting_as(&fan)
        .form([("status", "watching"), ("progress", "1"), ("score", "11")])
        .await
        .assert_invalid(&["score"]);
    assert_eq!(watchers(&series).await, 0);
}

#[laravel::test]
async fn a_new_episode_is_covered_until_the_fan_has_seen_it(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(3, Some(2)).await;
    let episode = format!("/series/{}/ep/2", series.slug);

    app.get(&episode)
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("covered", true);

    app.post(format!("{episode}/watched"))
        .acting_as(&fan)
        .await
        .assert_redirect();

    app.get(&episode)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("covered", false)
        .equals("entry.progress", 2);
    app.get(format!("/series/{}/ep/3", series.slug))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("covered", true);
}

#[laravel::test]
async fn the_shield_lifts_for_everyone_once_the_spoiler_window_passes(app: Application) {
    let series = series_with_episodes(2, Some(45)).await;

    app.get(format!("/series/{}/ep/1", series.slug))
        .await
        .assert_inertia()
        .equals("covered", false);
}

#[laravel::test]
async fn marking_an_earlier_episode_never_moves_progress_back(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(6, Some(60)).await;

    app.post(format!("/series/{}/ep/5/watched", series.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    app.post(format!("/series/{}/ep/2/watched", series.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    app.post(format!("/series/{}/ep/7/watched", series.slug))
        .acting_as(&fan)
        .await
        .assert_not_found();

    app.get(format!("/series/{}", series.slug))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("entry.progress", 5);
}

#[laravel::test]
async fn watchlists_are_public_on_profiles(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(4, Some(60)).await;
    app.put(format!("/series/{}/watchlist", series.slug))
        .acting_as(&fan)
        .form([("status", "planned"), ("progress", "0")])
        .await
        .assert_redirect();

    app.get(format!("/@{}/watchlist", fan.handle))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profiles/Watchlist")
        .equals("lines.0.status", "planned")
        .equals("lines.0.series.slug", series.slug.as_str());
}

#[laravel::test]
async fn only_catalogue_editors_can_add_series_and_episodes_and_remove_places(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    grant(&moderator, "moderator").await;
    let editor = User::factory().create().await.unwrap();
    grant(&editor, "catalogue").await;
    let form = [
        ("title", "Lantern Harbour"),
        ("format", "tv"),
        ("status", "airing"),
        ("spoiler_window_days", "14"),
        ("genres[]", "Slice of Life"),
    ];

    app.get("/desk/catalogue").acting_as(&fan).await.assert_not_found();
    app.get("/desk/catalogue")
        .acting_as(&moderator)
        .await
        .assert_forbidden();
    app.post("/desk/catalogue")
        .acting_as(&moderator)
        .form(form)
        .await
        .assert_forbidden();

    app.post("/desk/catalogue")
        .acting_as(&editor)
        .form(form)
        .await
        .assert_redirect();
    let series = Series::first_where(Series::slug.eq("lantern-harbour"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(series.spoiler_window_days, 14);

    app.post("/desk/catalogue/lantern-harbour/episodes")
        .acting_as(&editor)
        .form([
            ("title", "The first lamp"),
            ("aired_at", "2026-11-01T18:00"),
            ("duration_minutes", "24"),
        ])
        .await
        .assert_redirect();
    assert_eq!(Series::find(series.id).await.unwrap().unwrap().episodes_count, 1);

    let series_id = series.id;
    let audited =
        db::query!("SELECT count(*) FROM audit_logs WHERE subject_type = 'series' AND subject_id = {series_id}")
            .scalar::<i64>()
            .await
            .unwrap();
    assert_eq!(audited, Some(2));

    let place = create!(Place {
        name: "Lantern Pier",
        latitude: 34.69,
        longitude: 135.19,
    })
    .await
    .unwrap();
    let place_id = place.id;
    db::query!("INSERT INTO place_series (series_id, place_id, position) VALUES ({series_id}, {place_id}, 0)")
        .insert()
        .await
        .unwrap();
    app.get("/desk/catalogue/lantern-harbour")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("places.0.name", "Lantern Pier");
    let remove = format!("/desk/catalogue/lantern-harbour/places/{place_id}");
    app.delete(&remove).acting_as(&moderator).await.assert_forbidden();
    app.delete(&remove).acting_as(&editor).await.assert_redirect();
    app.delete(&remove).acting_as(&editor).await.assert_not_found();
    let listed = db::query!("SELECT count(*) FROM place_series WHERE series_id = {series_id}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(listed, Some(0));
    let removal =
        db::query!("SELECT count(*) FROM audit_logs WHERE action = 'place.removed' AND subject_id = {series_id}")
            .scalar::<i64>()
            .await
            .unwrap();
    assert_eq!(removal, Some(1));
}
