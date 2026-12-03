mod support;

use app::actions::{explore, search, tokens};
use app::models::{Series, User};
use laravel::db;
use laravel::db::sqlx::{AssertSqlSafe, Postgres, Row};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;
use support::{cast_in, series_with_episodes};

async fn titled(title: &str, romaji: &str, native: &str, synopsis: &str, watchers: i64) -> Series {
    create!(Series::factory() {
        title: title.to_owned(),
        title_romaji: Some(romaji.to_owned()),
        title_native: Some(native.to_owned()),
        synopsis: Some(synopsis.to_owned()),
        watchers_count: watchers,
    })
    .await
    .unwrap()
}

async fn publish(app: &Application, author: &User, body: &str, series: Option<&Series>) {
    let mut form = vec![("body", body.to_owned())];
    if let Some(series) = series {
        form.push(("series", series.slug.clone()));
    }
    app.post("/posts").acting_as(author).form(form).await.assert_redirect();
}

/// The slugs the quick search found among series, in order.
async fn series_found(app: &Application, q: &str) -> Vec<String> {
    let body: serde_json::Value = app
        .get(format!("/search/quick?q={}", urlencode(q)))
        .await
        .assert_ok()
        .json();
    body["series"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|series| series["slug"].as_str().unwrap().to_owned())
        .collect()
}

fn urlencode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[laravel::test]
async fn series_are_found_by_any_title_a_typo_or_a_word_in_the_synopsis(app: Application) {
    let spirited = titled(
        "Spirited Away",
        "Sen to Chihiro no Kamikakushi",
        "千と千尋の神隠し",
        "A girl wanders into a bathhouse for spirits, where a dragon helps her.",
        900,
    )
    .await;
    let naruto = titled("Naruto", "Naruto", "ナルト", "A loud ninja wants to be Hokage.", 800).await;
    let springs = titled(
        "Hot Spring Spirits",
        "Onsen no Seirei",
        "温泉の精霊",
        "Quiet stories.",
        5000,
    )
    .await;

    // An exact title beats a busier series that merely contains the words.
    assert_eq!(series_found(&app, "Spirited Away").await[0], spirited.slug);
    // Romaji, Japanese, a typo, and a word from the synopsis.
    assert_eq!(
        series_found(&app, "chihiro").await,
        std::slice::from_ref(&spirited.slug)
    );
    assert_eq!(
        series_found(&app, "千と千尋").await,
        std::slice::from_ref(&spirited.slug)
    );
    assert_eq!(series_found(&app, "narto").await, std::slice::from_ref(&naruto.slug));
    assert!(series_found(&app, "dragons").await.contains(&spirited.slug));
    // A title that starts with the query beats a busier one that only contains it.
    assert_eq!(
        series_found(&app, "spirit").await,
        [spirited.slug.clone(), springs.slug.clone()]
    );
    // Wildcards are literal, one letter is too little, and an overlong query is cut, not refused.
    assert!(series_found(&app, "100%").await.is_empty());
    assert!(series_found(&app, "n").await.is_empty());
    app.get(format!("/search/quick?q={}", "a".repeat(500)))
        .await
        .assert_ok();
}

#[laravel::test]
async fn characters_fans_and_tags_are_found_without_anything_private(app: Application) {
    let series = series_with_episodes(12, Some(30)).await;
    let mut tanjiro = cast_in(&[&series], 1).await;
    update!(tanjiro {
        name: "Tanjiro Kamado".to_owned()
    })
    .await
    .unwrap();

    let aiko = create!(User::factory() {
        name: "Aiko Tanaka".to_owned(),
        handle: "aiko_t".to_owned(),
        email: "aiko@private-mail.test".to_owned(),
    })
    .await
    .unwrap();
    let mut banned = create!(User::factory() { name: "Aiko Banned".to_owned() })
        .await
        .unwrap();
    update!(banned {
        banned_at: Some(laravel::now())
    })
    .await
    .unwrap();
    let mut joining = create!(User::factory() { name: "Aiko Joining".to_owned() })
        .await
        .unwrap();
    update!(joining { onboarded_at: None }).await.unwrap();

    publish(&app, &aiko, "Rewatching tonight #sakuga #sakugaclips", None).await;
    // A tag only a banned fan used isn't found (Fable review, finding 2).
    let mut spammer = create!(User::factory() { name: "Spam Bot".to_owned() }).await.unwrap();
    publish(&app, &spammer, "Buy now #sakugadeals", None).await;
    update!(spammer {
        banned_at: Some(laravel::now())
    })
    .await
    .unwrap();
    db::query!("UPDATE hashtags SET hidden_at = now() WHERE name = 'sakugaclips'")
        .update()
        .await
        .unwrap();

    let body: serde_json::Value = app.get("/search/quick?q=aiko").await.assert_ok().json();
    assert_eq!(
        body["fans"]["items"],
        json!([{
            "name": "Aiko Tanaka", "handle": "aiko_t", "avatar_url": null, "verified": false, "followers_count": 0,
        }])
    );
    let text = body.to_string();
    assert!(!text.contains("private-mail") && !text.contains("email"));

    // Found by handle with or without the @, never by e-mail.
    let body: serde_json::Value = app.get("/search/quick?q=%40aiko_t").await.json();
    assert_eq!(body["fans"]["items"][0]["handle"], "aiko_t");
    let body: serde_json::Value = app.get("/search/quick?q=private-mail").await.json();
    assert_eq!(body["fans"]["items"], json!([]));

    let body: serde_json::Value = app.get("/search/quick?q=%E7%AB%88%E9%96%80").await.json(); // 竈門
    assert_eq!(body["characters"]["items"][0]["slug"], tanjiro.slug);
    assert_eq!(body["characters"]["items"][0]["series"], series.title);
    let body: serde_json::Value = app.get("/search/quick?q=tanjro").await.json();
    assert_eq!(body["characters"]["items"][0]["name"], "Tanjiro Kamado");

    // Hidden tags aren't found; the `#` is optional.
    let body: serde_json::Value = app.get("/search/quick?q=%23sakuga").await.json();
    assert_eq!(body["tags"]["items"], json!([{ "name": "sakuga", "posts_count": 1 }]));

    // Two characters match fans and tags by prefix only, so the index can serve them.
    let body: serde_json::Value = app.get("/search/quick?q=ai").await.json();
    assert!(
        body["fans"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|fan| fan["handle"] == "aiko_t")
    );
    let body: serde_json::Value = app.get("/search/quick?q=ko").await.json();
    assert!(
        !body["fans"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|fan| fan["handle"] == "aiko_t")
    );
}

#[laravel::test]
async fn the_search_page_shows_each_kind_a_page_at_a_time(app: Application) {
    for n in 0..25 {
        titled(&format!("Bleach {n:02}"), "", "", "", 100 - n).await;
    }

    app.get("/search?q=bleach")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Search")
        .equals("results.kind", "all")
        .has_count("results.series.items", search::ALL.series as usize)
        .equals("results.series.more", true);
    app.get("/search?q=bleach&kind=series")
        .await
        .assert_inertia()
        .has_count("results.series.items", 20)
        .equals("results.series.more", true)
        .equals("results.series.items.0.title", "Bleach 00");
    app.get("/search?q=bleach&kind=series&page=2")
        .await
        .assert_inertia()
        .has_count("results.series.items", 5)
        .equals("results.series.more", false)
        .has_count("results.fans.items", 0);
    // Odd parameters fall back instead of failing.
    app.get("/search?q=bleach&kind=posts&page=zero")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("results.kind", "all")
        .equals("results.page", 1);
    app.get("/search?kind=series&page=99")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("results.page", search::MAX_PAGE)
        .has_count("results.series.items", 0);
}

#[laravel::test]
async fn explore_shows_this_weeks_tags_and_series_and_drops_a_hidden_tag_at_once(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let busy = series_with_episodes(12, Some(30)).await;
    let quiet = series_with_episodes(12, Some(30)).await;
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;

    publish(&app, &fan, "Episode one! #rewatch", Some(&busy)).await;
    publish(&app, &other, "Same here #rewatch #abuse", Some(&busy)).await;
    publish(&app, &fan, "Old news #oldtag", Some(&quiet)).await;
    db::query!("UPDATE posts SET created_at = now() - interval '8 days' WHERE body LIKE 'Old news%'")
        .update()
        .await
        .unwrap();
    db::query!(
        "UPDATE post_hashtags SET created_at = now() - interval '8 days' \
         WHERE hashtag_id = (SELECT id FROM hashtags WHERE name = 'oldtag')"
    )
    .update()
    .await
    .unwrap();
    explore::forget().await.unwrap();

    app.get("/explore")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Explore")
        .has_count("explore.trending", 2)
        .equals("explore.trending.0.name", "rewatch")
        .equals("explore.trending.0.posts", 2)
        .has_count("explore.active", 1)
        .equals("explore.active.0.series.slug", busy.slug.clone())
        .equals("explore.active.0.fans", 2);

    let abuse: i64 = db::query!("SELECT id FROM hashtags WHERE name = 'abuse'")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    app.post(format!("/desk/tags/{abuse}/hiding"))
        .acting_as(&moderator)
        .form([("reason", "Abusive")])
        .await
        .assert_redirect();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    app.get("/api/v1/explore")
        .token(token)
        .await
        .assert_ok()
        .assert_json_count_at("trending", 1)
        .assert_json_path("trending.0.name", "rewatch");
}

#[laravel::test]
async fn previews_carry_the_viewers_own_list_and_oshi_and_nothing_else(app: Application) {
    let series = series_with_episodes(12, Some(30)).await;
    let character = cast_in(&[&series], 1).await;
    let fan = User::factory().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();

    app.get(format!("/previews/series/{}", series.slug))
        .await
        .assert_ok()
        .assert_json_path("series.slug", series.slug.clone())
        .assert_json_path("watchlist", json!(null));
    app.put(format!("/series/{}/watchlist", series.slug))
        .acting_as(&fan)
        .form([("status", "watching"), ("progress", "2")])
        .await
        .assert_redirect();
    app.get(format!("/previews/series/{}", series.slug))
        .acting_as(&fan)
        .await
        .assert_json_path("watchlist", "watching");
    app.get(format!("/api/v1/series/{}/preview", series.slug))
        .token(token.clone())
        .await
        .assert_json_path("watchlist", "watching");
    // Another fan's list stays theirs.
    let stranger = User::factory().create().await.unwrap();
    app.get(format!("/previews/series/{}", series.slug))
        .acting_as(&stranger)
        .await
        .assert_json_path("watchlist", json!(null));

    app.put(format!("/characters/{}/oshi", character.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    // `acting_as` signs in the model as given; a real request reads the fan afresh.
    let fan = User::query()
        .filter(User::id.eq(fan.id))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get(format!("/previews/characters/{}", character.slug))
        .acting_as(&fan)
        .await
        .assert_json_path("mine", true)
        .assert_json_path("fans", 1)
        .assert_json_path("series.slug", series.slug.clone());
    app.get(format!("/api/v1/characters/{}/preview", character.slug))
        .token(token)
        .await
        .assert_json_path("mine", true);
    app.get(format!("/previews/characters/{}", character.slug))
        .await
        .assert_json_path("mine", false);

    app.get("/previews/series/no-such-series").await.assert_not_found();
    app.get("/previews/characters/no-such-character")
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_app_needs_a_token_from_a_fan_in_good_standing(app: Application) {
    let series = series_with_episodes(1, Some(30)).await;
    let character = cast_in(&[&series], 1).await;
    let suspended = create!(User::factory() { suspended_until: laravel::now().timestamp() + 72.hours() })
        .await
        .unwrap();
    let suspended_token = tokens::issue(&suspended, "phone").await.unwrap();

    for path in [
        "/api/v1/search?q=naruto".to_owned(),
        "/api/v1/search/quick?q=naruto".to_owned(),
        "/api/v1/explore".to_owned(),
        format!("/api/v1/series/{}/preview", series.slug),
        format!("/api/v1/characters/{}/preview", character.slug),
    ] {
        app.get(&path).await.assert_status(401);
        app.get(&path).token(suspended_token.clone()).await.assert_status(401);
    }

    // The website's search, Explore and previews are public, like the pages they lead to.
    app.get("/search?q=naruto").await.assert_ok();
    app.get("/explore").await.assert_ok();
}

#[laravel::test]
async fn searching_more_than_120_times_a_minute_is_refused(app: Application) {
    for _ in 0..120 {
        app.get("/search/quick?q=ab").await.assert_ok();
    }
    app.get("/search/quick?q=ab").await.assert_status(429);
    app.travel(1.minutes());
    app.get("/search/quick?q=ab").await.assert_ok();
}

#[laravel::test]
async fn each_search_statement_can_use_its_index_in_a_generic_plan(_app: Application) {
    // The plan Postgres keeps for a prepared statement after five runs sees only `$1`..`$5`.
    let plans = db::transaction(async |_| {
        let connection = db::default_connection_for::<Postgres>()?;
        connection.query("SET LOCAL enable_seqscan = off").statement().await?;
        connection
            .query("SET LOCAL plan_cache_mode = force_generic_plan")
            .statement()
            .await?;
        let mut plans = Vec::new();
        for (name, statement) in [("series", search::SERIES), ("characters", search::CHARACTERS)] {
            connection
                .query(AssertSqlSafe(format!(
                    "PREPARE {name}_search (text, text, text, bigint, bigint) AS {statement}"
                )))
                .statement()
                .await?;
            let rows = connection
                .query(AssertSqlSafe(format!(
                    "EXPLAIN EXECUTE {name}_search ('ab', '%ab%', 'ab%', 20, 0)"
                )))
                .select()
                .await?;
            let plan: Vec<String> = rows
                .iter()
                .map(|row| row.try_get::<String, _>(0))
                .collect::<Result<_, _>>()?;
            plans.push(plan.join("\n"));
            connection
                .query(AssertSqlSafe(format!("DEALLOCATE {name}_search")))
                .statement()
                .await?;
        }
        Ok(plans)
    })
    .await
    .unwrap();

    assert!(plans[0].contains("series_search_text_index"), "{}", plans[0]);
    assert!(plans[0].contains("series_search_words_index"), "{}", plans[0]);
    assert!(plans[1].contains("characters_search_text_index"), "{}", plans[1]);
}
