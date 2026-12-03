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
        .equals("filters.q", serde_json::Value::Null)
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
        ("genres[]", "Slice of life"),
        ("country", "JP"),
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

#[laravel::test]
async fn each_list_is_a_plain_statement_its_index_can_serve(_app: Application) {
    use app::actions::browse::{self, Browse, Format, Sort};

    let sql = |browse: Browse| format!("{:?}", browse::query(&browse).to_sql().unwrap());
    let popular = sql(Browse {
        page: 1,
        ..Default::default()
    });
    assert!(
        popular.contains(r#"order by \"watchers_count\" desc, \"id\" asc"#),
        "{popular}"
    );
    assert!(!popular.contains("where"), "an absent filter adds no SQL: {popular}");

    let combined = sql(Browse {
        genre: Some("Action"),
        format: Some(Format::Tv),
        sort: Sort::Newest,
        page: 1,
        ..Default::default()
    });
    assert!(
        combined.contains("(genres @> $1::jsonb)"),
        "the GIN index needs a bare @>: {combined}"
    );
    assert!(
        !combined.contains(" OR ") && !combined.contains("coalesce"),
        "{combined}"
    );
}

/// Four series that differ in every way Browse can tell apart.
async fn shelf() -> [Series; 4] {
    let make = async |title: &str,
                      format: &str,
                      status: &str,
                      country: &str,
                      premiered: &str,
                      watchers: i64,
                      genres: &[&str]| {
        let premiered: laravel::time::civil::Date = premiered.parse().unwrap();
        create!(Series::factory() {
            title: title.to_owned(),
            format: format.to_owned(),
            status: status.to_owned(),
            country: country.to_owned(),
            premiered_on: Some(premiered),
            watchers_count: watchers,
            genres: db::Json(genres.iter().map(|genre| (*genre).to_owned()).collect::<Vec<_>>()),
        })
        .await
        .unwrap()
    };

    [
        make(
            "The Apothecary Diaries",
            "tv",
            "airing",
            "JP",
            "2023-10-01",
            50,
            &["Mystery"],
        )
        .await,
        make(
            "Link Click",
            "ona",
            "finished",
            "CN",
            "2021-04-30",
            30,
            &["Mystery", "Supernatural"],
        )
        .await,
        make("Lookism", "ona", "upcoming", "KR", "2027-01-01", 0, &["Action"]).await,
        make("100% Pure", "movie", "finished", "JP", "2020-01-01", 10, &["Comedy"]).await,
    ]
}

fn slugs(series: &[&Series]) -> serde_json::Value {
    serde_json::Value::from(series.iter().map(|series| series.slug.clone()).collect::<Vec<_>>())
}

#[laravel::test]
async fn each_list_orders_and_narrows_the_catalogue(app: Application) {
    let [diaries, link, lookism, pure] = shelf().await;
    let listed = async |path: &str| {
        let page = app.get(path).await.assert_ok().assert_inertia();
        page.prop("series")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|series| series["slug"].clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        serde_json::Value::from(listed("/series").await),
        slugs(&[&diaries, &link, &pure, &lookism])
    );
    // Newest leaves out what hasn't started.
    assert_eq!(
        serde_json::Value::from(listed("/series?sort=newest").await),
        slugs(&[&diaries, &link, &pure])
    );
    // Asking for a status overrides that, Upcoming included.
    assert_eq!(
        serde_json::Value::from(listed("/series?sort=newest&status=upcoming").await),
        slugs(&[&lookism])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?status=airing").await),
        slugs(&[&diaries])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?origin=cn").await),
        slugs(&[&link])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?origin=kr").await),
        slugs(&[&lookism])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?format=movie").await),
        slugs(&[&pure])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?genre=Mystery").await),
        slugs(&[&diaries, &link])
    );
    // A hand-typed link in the wrong case still works.
    assert_eq!(
        serde_json::Value::from(listed("/series?genre=mystery&letter=L").await),
        slugs(&[&link])
    );
    assert_eq!(
        serde_json::Value::from(listed("/series?genre=Mystery&format=ona&sort=newest").await),
        slugs(&[&link])
    );

    // A to Z files "The Apothecary Diaries" under A and numbers first, and counts each letter.
    app.get("/series?sort=title")
        .await
        .assert_inertia()
        .equals("series.0.slug", pure.slug.as_str())
        .equals("series.1.slug", diaries.slug.as_str())
        .equals(
            "letters",
            json!([
                { "letter": "0", "count": 1 },
                { "letter": "a", "count": 1 },
                { "letter": "l", "count": 2 },
            ]),
        );
    assert_eq!(
        serde_json::Value::from(listed("/series?letter=l").await),
        slugs(&[&link, &lookism])
    );
    app.get("/series?letter=l")
        .await
        .assert_inertia()
        .equals("filters.sort", "title")
        .equals("filters.letter", "l");
    app.get("/series")
        .await
        .assert_inertia()
        .equals("letters", serde_json::Value::Null);

    // `%` and `_` in a search are the characters, not wildcards.
    assert_eq!(
        serde_json::Value::from(listed("/series?q=100%25").await),
        slugs(&[&pure])
    );
    assert_eq!(listed("/series?q=%25%25").await.len(), 0);
    assert_eq!(listed("/series?q=__").await.len(), 0);

    // What the menu doesn't offer is ignored, not an error or an empty page.
    app.get("/series?sort=sideways&format=vhs&origin=xx&letter=ab&genre=mysteries")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("filters.sort", "popular")
        .equals("filters.format", serde_json::Value::Null)
        .equals("filters.origin", serde_json::Value::Null)
        .equals("filters.letter", serde_json::Value::Null)
        .equals("filters.genre", serde_json::Value::Null)
        .has_count("series", 4);

    // The header's menu comes with the page.
    app.get("/series")
        .await
        .assert_inertia()
        .equals("browse.origins.1.label", "Donghua")
        .equals("browse.lists.1.query.sort", "newest")
        .has_count("browse.genres", 20);
}

#[laravel::test]
async fn a_to_z_skips_leading_punctuation_and_files_other_letters_under_the_number_row(app: Application) {
    for title in ["[Oshi no Ko]", ".hack//Sign", "Élite", "The 8th Son?"] {
        create!(Series::factory() { title: title.to_owned() }).await.unwrap();
    }

    app.get("/series?sort=title").await.assert_inertia().equals(
        "letters",
        json!([
            { "letter": "0", "count": 2 },
            { "letter": "h", "count": 1 },
            { "letter": "o", "count": 1 },
        ]),
    );
}

#[laravel::test]
async fn pages_of_equal_series_never_repeat_or_skip_one(app: Application) {
    for _ in 0..30 {
        create!(Series::factory() { watchers_count: 7 }).await.unwrap();
    }

    let mut seen = std::collections::HashSet::new();
    for (page, expected, more) in [(1, 24, true), (2, 6, false)] {
        let response = app
            .get(format!("/series?page={page}"))
            .await
            .assert_ok()
            .assert_inertia();
        let series = response.prop("series").unwrap().as_array().unwrap();
        assert_eq!(series.len(), expected);
        assert_eq!(response.prop("has_more"), Some(&serde_json::Value::Bool(more)));
        for item in series {
            assert!(seen.insert(item["id"].as_i64().unwrap()), "page {page} repeats {item}");
        }
    }
    assert_eq!(seen.len(), 30);
}
