mod support;

use app::actions::watchlist;
use app::models::{Post, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

async fn latest_post() -> Post {
    Post::query()
        .order_by(Post::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a post was written")
}

#[laravel::test]
async fn a_fan_posts_about_an_episode_with_a_picture(app: Application) {
    let disk = storage::fake("public").unwrap();
    let fan = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;

    let response = app
        .post("/posts")
        .acting_as(&fan)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([
            ("body", "That ending!\u{202E} Worth the wait."),
            ("alts[]", "A sketch of the final scene"),
            ("series", series.slug.as_str()),
            ("episode", "3"),
            ("spoiler", "1"),
        ])
        .await;

    let post = latest_post().await;
    response.assert_redirect_to(format!("/p/{}", post.id));
    assert_eq!(post.body, "That ending! Worth the wait.");
    assert_eq!(
        (post.series_id, post.episode_number, post.spoiler),
        (Some(series.id), Some(3), true)
    );
    assert_eq!(post.images_count, 1);

    let post_id = post.id;
    let path = db::query!("SELECT path FROM post_images WHERE post_id = {post_id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert!(path.starts_with("posts/") && path.ends_with(".jpg"));
    disk.assert_exists(&path).await;

    // The author always sees their own post, spoiler or not.
    app.get(format!("/p/{}", post.id))
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Show")
        .equals("post.covered", false)
        .equals("post.body", "That ending! Worth the wait.")
        .equals("post.pictures.0.alt", "A sketch of the final scene")
        .equals("post.pictures.0.url", format!("/storage/{path}").as_str())
        .equals("post.series.slug", series.slug.as_str())
        .equals("post.episode", 3)
        .equals("post.is_own", true);
}

#[laravel::test]
async fn a_post_needs_words_or_a_picture_and_a_real_episode(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(2, Some(60)).await;

    app.post("/posts")
        .acting_as(&fan)
        .form([("body", "   ")])
        .await
        .assert_invalid(&["body"]);
    app.post("/posts")
        .acting_as(&fan)
        .form([("body", "Hi"), ("series", "not-a-series")])
        .await
        .assert_invalid(&["series"]);
    app.post("/posts")
        .acting_as(&fan)
        .form([("body", "Hi"), ("series", series.slug.as_str()), ("episode", "9")])
        .await
        .assert_invalid(&["episode"]);
    app.post("/posts")
        .acting_as(&fan)
        .form([("body", "x".repeat(2001).as_str())])
        .await
        .assert_invalid(&["body"]);

    assert_eq!(Post::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_picture_that_cannot_be_read_stores_nothing(app: Application) {
    let disk = storage::fake("public").unwrap();
    let fan = User::factory().create().await.unwrap();

    app.post("/posts")
        .acting_as(&fan)
        .attach("photos[]", Attachment::from_path("tests/fixtures/huge-header.png"))
        .form([("body", "Look at this")])
        .await
        .assert_invalid(&["photos"]);

    assert_eq!(Post::query().count().await.unwrap(), 0);
    disk.assert_missing("posts").await;
}

#[laravel::test]
async fn a_spoiler_stays_covered_until_the_fan_has_seen_the_episode(app: Application) {
    let author = User::factory().create().await.unwrap();
    let reader = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    app.post("/posts")
        .acting_as(&author)
        .form([
            ("body", "Nobody expected the twist in episode three."),
            ("series", series.slug.as_str()),
            ("episode", "3"),
            ("spoiler", "1"),
        ])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let episode_page = format!("/series/{}/ep/3", series.slug);

    // Covered text never leaves the server: not for a guest, not for a fan who's behind.
    app.get(&episode_page)
        .await
        .assert_inertia()
        .equals("posts.0.id", post.id)
        .equals("posts.0.covered", true)
        .equals("posts.0.body", json!(null));
    app.get(&episode_page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("posts.0.covered", true);
    assert!(!app.get(&episode_page).acting_as(&reader).await.text().contains("twist"));

    // The preview a chat app draws from the link gives nothing away either.
    let shared = app.get(format!("/p/{}", post.id)).await.text();
    assert!(shared.contains("A spoiler about"), "no spoiler preview in: {shared}");
    assert!(!shared.contains("twist"));

    // Choosing to see it uncovers that one post.
    app.get(format!("/p/{}?show=1", post.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("post.covered", false)
        .equals("post.body", "Nobody expected the twist in episode three.");

    watchlist::mark_watched(&reader, &series, 3).await.unwrap();
    app.get(&episode_page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("posts.0.covered", false)
        .equals("posts.0.body", "Nobody expected the twist in episode three.");
}

#[laravel::test]
async fn a_spoiler_about_a_whole_series_waits_until_the_fan_finishes_it(app: Application) {
    let author = User::factory().create().await.unwrap();
    let reader = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(2, Some(400)).await;
    app.post("/posts")
        .acting_as(&author)
        .form([
            ("body", "The last arc changes everything."),
            ("series", series.slug.as_str()),
            ("spoiler", "1"),
        ])
        .await
        .assert_redirect();
    let page = format!("/@{}", author.handle);

    app.get(&page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("posts.0.covered", true);

    watchlist::mark_watched(&reader, &series, 2).await.unwrap();
    app.get(&page)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("posts.0.covered", false);
}

#[laravel::test]
async fn only_the_author_deletes_a_post_and_its_pictures_go_with_it(app: Application) {
    let disk = storage::fake("public").unwrap();
    let author = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    app.post("/posts")
        .acting_as(&author)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "Cosplay day")])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let post_id = post.id;
    let path = db::query!("SELECT path FROM post_images WHERE post_id = {post_id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();

    app.delete(format!("/p/{}", post.id))
        .acting_as(&other)
        .await
        .assert_not_found();
    disk.assert_exists(&path).await;

    app.delete(format!("/p/{}", post.id))
        .acting_as(&author)
        .await
        .assert_redirect_to(format!("/@{}", author.handle));
    assert!(Post::find(post.id).await.unwrap().is_none());
    disk.assert_missing(&path).await;
    app.get(format!("/p/{}", post.id)).await.assert_not_found();
}

#[laravel::test]
async fn staff_remove_posts_of_people_below_them_and_can_restore_them(app: Application) {
    let author = User::factory().create().await.unwrap();
    let admin = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    support::grant(&moderator, "moderator").await;
    app.post("/posts")
        .acting_as(&author)
        .form([("body", "Buy followers here")])
        .await
        .assert_redirect();
    let post = latest_post().await;
    app.post("/posts")
        .acting_as(&admin)
        .form([("body", "Welcome, everyone")])
        .await
        .assert_redirect();
    let admins_post = latest_post().await;

    app.get("/desk/posts").acting_as(&fan).await.assert_not_found();
    app.get("/desk/posts")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .component("desk/posts/Index")
        .equals("posts.0.id", admins_post.id)
        .equals("posts.1.id", post.id);

    app.post(format!("/desk/posts/{}/removal", admins_post.id))
        .acting_as(&moderator)
        .form([("reason", "Testing")])
        .await
        .assert_forbidden();
    app.post(format!("/desk/posts/{}/removal", post.id))
        .acting_as(&moderator)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();

    app.get(format!("/p/{}", post.id))
        .acting_as(&fan)
        .await
        .assert_not_found();
    app.get(format!("/@{}", author.handle))
        .await
        .assert_inertia()
        .equals("posts", json!([]));
    app.get(format!("/p/{}", post.id))
        .acting_as(&author)
        .await
        .assert_inertia()
        .equals("post.removed.reason", "Spam");
    app.get("/desk/posts?state=removed")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("posts.0.id", post.id);
    let audited = db::query!("SELECT count(*) FROM audit_logs WHERE action = 'post.removed'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(audited, Some(1));

    app.delete(format!("/desk/posts/{}/removal", post.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    app.get(format!("/p/{}", post.id)).acting_as(&fan).await.assert_ok();
}

#[laravel::test]
async fn a_banned_authors_posts_disappear(app: Application) {
    let mut author = User::factory().create().await.unwrap();
    app.post("/posts")
        .acting_as(&author)
        .form([("body", "Hello")])
        .await
        .assert_redirect();
    let post = latest_post().await;

    update!(author {
        banned_at: laravel::now()
    })
    .await
    .unwrap();

    app.get(format!("/p/{}", post.id)).await.assert_not_found();
}

#[laravel::test]
async fn the_app_posts_reads_and_deletes(app: Application) {
    storage::fake("public").unwrap();
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = support::series_with_episodes(2, Some(60)).await;

    app.post("/api/v1/posts").await.assert_status(401);
    let response = app
        .post("/api/v1/posts")
        .token(&token)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([
            ("body", "From my phone"),
            ("series", series.slug.as_str()),
            ("episode", "2"),
        ])
        .await;
    response
        .assert_ok()
        .assert_json_path("body", "From my phone")
        .assert_json_path("episode", 2)
        .assert_json_path("pictures_count", 1);
    let post = latest_post().await;

    app.get(format!("/api/v1/users/{}/posts", fan.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("posts.0.id", post.id)
        .assert_json_path("next", json!(null));
    app.get(format!("/api/v1/series/{}/episodes/2/posts", series.slug))
        .token(&token)
        .await
        .assert_json_path("posts.0.id", post.id);
    app.delete(format!("/api/v1/posts/{}", post.id))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("deleted", true);
    app.get(format!("/api/v1/posts/{}", post.id))
        .token(&token)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn profiles_page_through_posts_twenty_at_a_time(app: Application) {
    let author = User::factory().create().await.unwrap();
    for _ in 0..21 {
        Post::factory().for_(Post::user, &author).create().await.unwrap();
    }
    let oldest = Post::query().order_by(Post::id.asc()).first().await.unwrap().unwrap();
    let page = app.get(format!("/@{}", author.handle)).await;
    let page = page.assert_inertia();
    let next = page
        .prop("older")
        .and_then(|next| next.as_i64())
        .expect("a second page");

    app.get(format!("/@{}?before={next}", author.handle))
        .await
        .assert_inertia()
        .equals("posts.0.id", oldest.id)
        .equals("older", json!(null));
}
