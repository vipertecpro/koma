mod support;

use app::actions::watchlist::{self, Status};
use app::actions::{blocks, follows, tokens};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn fan() -> User {
    User::factory().create().await.unwrap()
}

async fn fresh(user: &User) -> User {
    User::find(user.id).await.unwrap().unwrap()
}

async fn block(app: &Application, me: &User, them: &User) {
    app.post(format!("/@{}/block", them.handle))
        .acting_as(me)
        .await
        .assert_redirect();
}

#[laravel::test]
async fn blocking_ends_follows_both_ways_and_keeps_the_counts_true(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    follows::follow(&ayu, &ben).await.unwrap();
    follows::follow(&ben, &ayu).await.unwrap();

    block(&app, &ayu, &ben).await;

    assert!(!follows::is_following(ayu.id, ben.id).await.unwrap());
    assert!(!follows::is_following(ben.id, ayu.id).await.unwrap());
    let (ayu, ben) = (fresh(&ayu).await, fresh(&ben).await);
    assert_eq!((ayu.followers_count, ayu.following_count), (0, 0));
    assert_eq!((ben.followers_count, ben.following_count), (0, 0));

    // Neither can follow the other again while the block stands, from the website or the app.
    app.post(format!("/@{}/follow", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_not_found();
    let token = tokens::issue(&ben, "phone").await.unwrap();
    app.post(format!("/api/v1/users/{}/follow", ayu.handle))
        .token(&token)
        .await
        .assert_not_found();
    // A follow that slips past the page still finds the block under the lock.
    assert!(!follows::follow(&ayu, &ben).await.unwrap());
    assert!(!follows::is_following(ben.id, ayu.id).await.unwrap());
}

#[laravel::test]
async fn a_blocked_fan_finds_no_profile_anywhere(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    block(&app, &ayu, &ben).await;
    let token = tokens::issue(&ben, "phone").await.unwrap();

    for path in ["", "/watchlist", "/card", "/followers", "/following"] {
        app.get(format!("/@{}{path}", ayu.handle))
            .acting_as(&ben)
            .await
            .assert_not_found();
    }
    app.get(format!("/api/v1/users/{}", ayu.handle))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/users/{}/posts", ayu.handle))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/users/{}/followers", ayu.handle))
        .token(&token)
        .await
        .assert_not_found();
    for path in ["/watchlist", "/card"] {
        app.get(format!("/api/v1/users/{}{path}", ayu.handle))
            .token(&token)
            .await
            .assert_not_found();
    }

    // Asking to block back, or to mute, can't be used to learn who blocked you.
    app.post(format!("/@{}/block", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_not_found();
    app.post(format!("/@{}/mute", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_not_found();

    // Guests and everyone else still see Ayu.
    app.get(format!("/@{}", ayu.handle)).await.assert_ok();
}

#[laravel::test]
async fn the_blocker_sees_only_who_they_blocked_and_the_way_back(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    create!(Post {
        user_id: ben.id,
        body: "Hello from Ben"
    })
    .await
    .unwrap();
    block(&app, &ayu, &ben).await;

    app.get(format!("/@{}", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profiles/Show")
        .equals("relation.blocking", true)
        .has_count("posts", 0)
        .missing("relation.blocked_by");

    let token = tokens::issue(&ayu, "phone").await.unwrap();
    app.get(format!("/api/v1/users/{}", ben.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("blocking", true);
    app.get(format!("/api/v1/users/{}/posts", ben.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("posts", json!([]));

    app.delete(format!("/@{}/block", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_redirect();
    app.get(format!("/@{}", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .equals("relation.blocking", false)
        .has_count("posts", 1);
}

#[laravel::test]
async fn blocked_posts_and_comments_vanish_from_every_path(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let series = support::series_with_episodes(2, Some(60)).await;
    let ayus = create!(Post {
        user_id: ayu.id,
        body: "Ayu on episode 1",
        series_id: Some(series.id),
        episode_number: Some(1),
    })
    .await
    .unwrap();
    let chos = create!(Post {
        user_id: cho.id,
        body: "Cho on episode 1",
        series_id: Some(series.id),
        episode_number: Some(1),
    })
    .await
    .unwrap();
    let comment = create!(Comment {
        post_id: chos.id,
        user_id: ayu.id,
        body: "Ayu under Cho's post",
    })
    .await
    .unwrap();
    db::query!("UPDATE posts SET comments_count = 1")
        .update()
        .await
        .unwrap();
    block(&app, &ben, &ayu).await;
    let token = tokens::issue(&ben, "phone").await.unwrap();

    // The post's own page, on the website and in the app.
    app.get(format!("/p/{}", ayus.id))
        .acting_as(&ben)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/posts/{}", ayus.id))
        .token(&token)
        .await
        .assert_not_found();

    // The episode's talk.
    let episode = format!("/series/{}/ep/1", series.slug);
    app.get(&episode)
        .acting_as(&ben)
        .await
        .assert_inertia()
        .has_count("posts", 1)
        .equals("posts.0.id", chos.id);
    app.get(format!("/api/v1/series/{}/episodes/1/posts", series.slug))
        .token(&token)
        .await
        .assert_json_path("posts.0.id", chos.id)
        .assert_json_count_at("posts", 1);

    // Comments under someone else's post.
    app.get(format!("/p/{}", chos.id))
        .acting_as(&ben)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .has_count("discussion.comments", 0);
    app.get(format!("/api/v1/posts/{}/comments", chos.id))
        .token(&token)
        .await
        .assert_json_count_at("comments", 0);

    // Ben can't comment on Ayu's post, reply to Ayu's comment, or mention Ayu.
    app.post(format!("/p/{}/comments", ayus.id))
        .acting_as(&ben)
        .form([("body", "Hi")])
        .await
        .assert_not_found();
    app.post(format!("/comments/{}/replies", comment.id))
        .acting_as(&ben)
        .form([("body", "Hi")])
        .await
        .assert_not_found();
    app.post(format!("/api/v1/comments/{}/replies", comment.id))
        .token(&token)
        .json(json!({ "body": "Hi" }))
        .await
        .assert_not_found();
    app.post(format!("/p/{}/comments", chos.id))
        .acting_as(&ben)
        .form([("body", format!("What do you think, @{}?", ayu.handle).as_str())])
        .await
        .assert_invalid(&["body"]);
    app.post("/posts")
        .acting_as(&ben)
        .form([("body", format!("hey @{}", ayu.handle.to_uppercase()).as_str())])
        .await
        .assert_invalid(&["body"]);
    // A full-width ＠, as a Japanese keyboard types it, is a mention too (Fable N11).
    app.post("/posts")
        .acting_as(&ben)
        .form([("body", format!("＠{}さん、見て", ayu.handle).as_str())])
        .await
        .assert_invalid(&["body"]);

    // And the other way round: the block works both ways.
    app.get(format!("/p/{}", chos.id)).acting_as(&ayu).await.assert_ok();
    app.post(format!("/p/{}/comments", chos.id))
        .acting_as(&ayu)
        .form([("body", format!("@{} hello", ben.handle).as_str())])
        .await
        .assert_invalid(&["body"]);
}

#[laravel::test]
async fn muting_quiets_lists_for_the_muter_only(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let series = support::series_with_episodes(1, Some(60)).await;
    let bens = create!(Post {
        user_id: ben.id,
        body: "Ben on episode 1",
        series_id: Some(series.id),
        episode_number: Some(1),
    })
    .await
    .unwrap();
    let chos = create!(Post {
        user_id: cho.id,
        body: "Cho's post"
    })
    .await
    .unwrap();
    create!(Comment {
        post_id: chos.id,
        user_id: ben.id,
        body: "Ben's comment",
    })
    .await
    .unwrap();

    app.post(format!("/@{}/mute", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_redirect();

    let episode = format!("/series/{}/ep/1", series.slug);
    app.get(&episode)
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .has_count("posts", 0);
    app.get(format!("/p/{}", chos.id))
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .has_count("discussion.comments", 0);

    // Going to Ben's profile, or a link to his post, still works: Ayu asked for it by name.
    app.get(format!("/@{}", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .equals("relation.muting", true)
        .has_count("posts", 1);
    app.get(format!("/p/{}", bens.id)).acting_as(&ayu).await.assert_ok();

    // Ben isn't told and sees nothing different; Cho still sees Ben everywhere.
    app.get(format!("/@{}", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_inertia()
        .equals("relation.muting", false)
        .equals("relation.blocking", false);
    app.get(&episode)
        .acting_as(&cho)
        .await
        .assert_inertia()
        .has_count("posts", 1);
    // Following stays as it was.
    assert!(!blocks::between(ayu.id, ben.id).await.unwrap());
}

#[laravel::test]
async fn safety_settings_list_and_undo_blocks_and_mutes(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    block(&app, &ayu, &ben).await;
    app.post(format!("/@{}/mute", cho.handle))
        .acting_as(&ayu)
        .await
        .assert_redirect();

    app.get("/settings/safety")
        .acting_as(&ayu)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Safety")
        .has_count("blocked", 1)
        .equals("blocked.0.handle", ben.handle.as_str())
        .has_count("muted", 1)
        .equals("muted.0.handle", cho.handle.as_str());
    app.get("/settings/safety").await.assert_redirect_to("/login");

    let token = tokens::issue(&ayu, "phone").await.unwrap();
    app.get("/api/v1/me/blocks")
        .token(&token)
        .await
        .assert_json_path("data.0.handle", ben.handle.as_str());
    app.delete(format!("/api/v1/users/{}/mute", cho.handle))
        .token(&token)
        .await
        .assert_json_path("muting", false);
    app.get("/api/v1/me/mutes")
        .token(&token)
        .await
        .assert_json_count_at("data", 0);
}

#[laravel::test]
async fn nobody_can_undo_someone_elses_block(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    block(&app, &ayu, &ben).await;

    // Ben's "unblock" only ever touches Ben's own blocks, so Ayu's stands.
    app.delete(format!("/@{}/block", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_redirect();
    assert!(blocks::between(ayu.id, ben.id).await.unwrap());
    app.get(format!("/@{}", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_not_found();

    // Guests can't block anyone, and nobody can block themselves.
    app.post(format!("/@{}/block", ben.handle))
        .await
        .assert_redirect_to("/login");
    app.post(format!("/@{}/block", ayu.handle))
        .acting_as(&ayu)
        .await
        .assert_redirect();
    assert!(!blocks::between(ayu.id, ayu.id).await.unwrap());
}

#[laravel::test]
async fn home_never_suggests_someone_blocked_or_muted(app: Application) {
    let (me, blocker, muted, other) = (fan().await, fan().await, fan().await, fan().await);
    block(&app, &blocker, &me).await;
    app.post(format!("/@{}/mute", muted.handle))
        .acting_as(&me)
        .await
        .assert_redirect();

    let response = app.get("/home").acting_as(&me).await;
    response.assert_ok();
    response.assert_inertia().has_count("suggestions", 1);
    assert!(response.text().contains(&other.handle));
    assert!(!response.text().contains(&blocker.handle));
}

/// The ids of the posts in a JSON list.
fn ids(body: &serde_json::Value, at: &str) -> Vec<i64> {
    body[at]
        .as_array()
        .unwrap()
        .iter()
        .map(|post| post["id"].as_i64().unwrap())
        .collect()
}

#[laravel::test]
async fn blocks_and_mutes_reach_the_feed_saved_posts_tags_and_fan_search(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let series = support::series_with_episodes(1, Some(60)).await;
    for watcher in [&ayu, &ben, &cho] {
        watchlist::save(watcher, &series, Status::Watching, 1, None)
            .await
            .unwrap();
    }
    let mut written = Vec::new();
    for author in [&ben, &cho] {
        app.post("/posts")
            .acting_as(author)
            .form([
                ("body", "Episode 1 #frieren"),
                ("series", series.slug.as_str()),
                ("episode", "1"),
            ])
            .await
            .assert_redirect();
        written.push(
            Post::query()
                .order_by(Post::id.desc())
                .first()
                .await
                .unwrap()
                .unwrap()
                .id,
        );
    }
    let (bens, chos) = (written[0], written[1]);
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    for post in [bens, chos] {
        app.post(format!("/api/v1/posts/{post}/save"))
            .token(&token)
            .await
            .assert_ok();
    }
    let lists = async || {
        let feed = app.get("/api/v1/feed").token(&token).await.assert_ok().json();
        let saved = app.get("/api/v1/saved").token(&token).await.assert_ok().json();
        let tag = app.get("/api/v1/tags/frieren").token(&token).await.assert_ok().json();
        (ids(&feed, "posts"), ids(&saved, "posts"), ids(&tag, "posts"))
    };
    let found = async |path: String| -> bool {
        let body = app.get(path).token(&token).await.assert_ok().json();
        body["fans"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|fan| fan["handle"] == ben.handle.as_str())
    };
    assert_eq!(lists().await, (vec![chos, bens], vec![chos, bens], vec![chos, bens]));
    assert!(found(format!("/api/v1/search/quick?q={}", ben.handle)).await);

    // A mute quiets the feed and the tag page, never what Ayu chose to keep, nor search.
    app.post(format!("/@{}/mute", ben.handle))
        .acting_as(&ayu)
        .await
        .assert_redirect();
    assert_eq!(lists().await, (vec![chos], vec![chos, bens], vec![chos]));
    assert!(found(format!("/api/v1/search/quick?q={}", ben.handle)).await);

    // A block takes Ben out of all of them, the website's feed and search included, and Ben loses
    // Ayu the same way.
    block(&app, &ayu, &ben).await;
    assert_eq!(lists().await, (vec![chos], vec![chos], vec![chos]));
    assert!(!found(format!("/api/v1/search/quick?q={}", ben.handle)).await);
    assert!(!found(format!("/api/v1/search?q={}&kind=fans", ben.handle)).await);
    app.get("/home")
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .has_count("feed.data", 1)
        .equals("feed.data.0.id", chos);
    let web: serde_json::Value = app
        .get(format!("/search/quick?q={}", ayu.handle))
        .acting_as(&ben)
        .await
        .assert_ok()
        .json();
    assert_eq!(web["fans"]["items"], json!([]));
    // A guest still finds both.
    let guest: serde_json::Value = app.get(format!("/search/quick?q={}", ayu.handle)).await.json();
    assert_eq!(guest["fans"]["items"][0]["handle"], ayu.handle.as_str());
}

#[laravel::test]
async fn a_block_hides_what_the_blocked_fan_did_from_notifications(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    follows::follow(&ben, &ayu).await.unwrap();
    follows::follow(&cho, &ayu).await.unwrap();
    let ayus = create!(Post {
        user_id: ayu.id,
        body: "Ayu's post"
    })
    .await
    .unwrap();
    app.post(format!("/p/{}/reaction", ayus.id))
        .acting_as(&ben)
        .form([("kind", "doki")])
        .await
        .assert_ok();
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 2);

    block(&app, &ayu, &ben).await;

    // Ben's reaction is gone; the follow group is Cho's alone, counted without Ben.
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("notifications", 1)
        .assert_json_path("notifications.0.kind", "follow")
        .assert_json_path("notifications.0.actor.handle", cho.handle.as_str())
        .assert_json_path("notifications.0.others", 0);
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 1);
    app.get("/notifications")
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .has_count("notifications.data", 1);
}
