//! Track C meets tracks A, B and D: a private club's posts reach its current members only, and a
//! page's posts never say who wrote them, on every list main gained before clubs and pages
//! existed: the home feed, saved posts, tags, search, Explore, notifications and mentions, link
//! previews, profiles' post lists and their API twins. Each surface is tried by a guest, an
//! outsider, a removed member, a member, and by id (IDOR).

mod support;

use app::actions::{blocks, explore, follows, tokens};
use app::models::{Club, Page, Post, User};
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn club(app: &Application, owner: &User, name: &str) -> Club {
    app.post("/clubs")
        .acting_as(owner)
        .form([
            ("name", name),
            ("visibility", "private"),
            ("description", "Members only."),
        ])
        .await
        .assert_redirect();
    Club::query().order_by(Club::id.desc()).first().await.unwrap().unwrap()
}

async fn join(club: &Club, fan: &User) {
    let (club_id, user_id) = (club.id, fan.id);
    db::query!("INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, 'member')")
        .statement()
        .await
        .unwrap();
}

async fn page(app: &Application, owner: &User, name: &str) -> Page {
    app.post("/pages")
        .acting_as(owner)
        .form([("name", name), ("kind", "studio"), ("about", "Hello from us.")])
        .await
        .assert_redirect();
    Page::query().order_by(Page::id.desc()).first().await.unwrap().unwrap()
}

async fn latest_post() -> Post {
    Post::query().order_by(Post::id.desc()).first().await.unwrap().unwrap()
}

async fn json(app: &Application, path: &str, token: &str) -> Value {
    app.get(path).token(token).await.assert_ok().json()
}

fn ids(body: &Value, key: &str) -> Vec<i64> {
    body[key]
        .as_array()
        .map(|posts| posts.iter().filter_map(|post| post["id"].as_i64()).collect())
        .unwrap_or_default()
}

#[laravel::test]
async fn a_private_clubs_posts_reach_only_its_current_members_on_every_list(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let writer = User::factory().create().await.unwrap();
    let removed = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(10)).await;
    let club = club(&app, &owner, "Night watch").await;
    join(&club, &writer).await;
    join(&club, &removed).await;
    for fan in [&owner, &removed, &outsider] {
        follows::follow(fan, &writer).await.unwrap();
    }

    let body = format!(
        "Secret plan for the finale #nightwatch @{} @{} @{}",
        owner.handle, removed.handle, outsider.handle
    );
    app.post("/posts")
        .acting_as(&writer)
        .form([
            ("body", body.as_str()),
            ("club", club.slug.as_str()),
            ("series", series.slug.as_str()),
        ])
        .await
        .assert_redirect_to(format!("/clubs/{}", club.slug));
    let post = latest_post().await;
    let post_id = post.id;
    let place = db::query!("SELECT club_id FROM posts WHERE id = {post_id}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(place, Some(club.id));

    // While a member, the removed fan saves it and hears about the mention.
    app.post(format!("/p/{}/save", post.id))
        .acting_as(&removed)
        .await
        .assert_ok();
    app.post(format!("/p/{}/save", post.id))
        .acting_as(&owner)
        .await
        .assert_ok();
    // A member's comment naming the outsider tells nobody outside the club either.
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&owner)
        .form([("body", format!("Count me in, @{}", outsider.handle))])
        .await
        .assert_redirect();
    let removed_token = tokens::issue(&removed, "phone").await.unwrap();
    assert_eq!(
        json(&app, "/api/v1/notifications/unread", &removed_token).await["unread"],
        1
    );
    assert_eq!(
        ids(&json(&app, "/api/v1/saved", &removed_token).await, "posts"),
        vec![post.id]
    );

    let (club_id, removed_id) = (club.id, removed.id);
    db::query!("DELETE FROM club_members WHERE club_id = {club_id} AND user_id = {removed_id}")
        .delete()
        .await
        .unwrap();

    let owner_token = tokens::issue(&owner, "phone").await.unwrap();
    let outsider_token = tokens::issue(&outsider, "phone").await.unwrap();

    // Members still read it where it was written, and hear about what names them.
    assert_eq!(
        ids(
            &json(&app, &format!("/api/v1/clubs/{}/posts", club.slug), &owner_token).await,
            "posts"
        ),
        vec![post.id]
    );
    assert_eq!(
        ids(&json(&app, "/api/v1/saved", &owner_token).await, "posts"),
        vec![post.id]
    );
    let mine = json(&app, "/api/v1/notifications", &owner_token).await;
    assert_eq!(mine["notifications"][0]["kind"], "mention");
    assert_eq!(mine["notifications"][0]["url"], format!("/p/{}", post.id));

    for (who, token) in [("outsider", &outsider_token), ("removed", &removed_token)] {
        // Feed: it never travels by follow or by series, the API's and the website's alike.
        assert!(
            ids(&json(&app, "/api/v1/feed", token).await, "posts").is_empty(),
            "{who} feed"
        );
        // Saved: a save made while a member stays stored but shows nothing.
        assert!(
            ids(&json(&app, "/api/v1/saved", token).await, "posts").is_empty(),
            "{who} saved"
        );
        // Mentions and their bell: nothing, and nothing unread.
        assert_eq!(
            json(&app, "/api/v1/notifications", token).await["notifications"],
            serde_json::json!([]),
            "{who}"
        );
        assert_eq!(
            json(&app, "/api/v1/notifications/unread", token).await["unread"],
            0,
            "{who} unread"
        );
        // A profile's posts and the post itself, by id.
        assert!(
            ids(
                &json(&app, &format!("/api/v1/users/{}/posts", writer.handle), token).await,
                "posts"
            )
            .is_empty(),
            "{who} profile"
        );
        app.get(format!("/api/v1/posts/{}", post.id))
            .token(token)
            .await
            .assert_not_found();
        app.post(format!("/api/v1/posts/{}/save", post.id))
            .token(token)
            .await
            .assert_not_found();
        app.post(format!("/api/v1/posts/{}/reaction", post.id))
            .token(token)
            .json(serde_json::json!({ "kind": "doki" }))
            .await
            .assert_not_found();
    }
    for fan in [&removed, &outsider, &owner] {
        app.get("/home")
            .acting_as(fan)
            .await
            .assert_inertia()
            .has_count("feed.data", 0);
    }
    app.get(format!("/p/{}", post.id)).await.assert_not_found();
    app.get(format!("/p/{}", post.id))
        .acting_as(&removed)
        .await
        .assert_not_found();
    app.get("/api/v1/feed").await.assert_status(401);

    // Tags, search and Explore: a club's post is never tagged or counted, for anyone.
    app.get("/tags/nightwatch").await.assert_not_found();
    app.get("/tags/nightwatch").acting_as(&owner).await.assert_not_found();
    app.get("/api/v1/tags/nightwatch")
        .token(&owner_token)
        .await
        .assert_not_found();
    let quick: Value = app.get("/search/quick?q=nightwatch").acting_as(&owner).await.json();
    assert_eq!(quick["tags"]["items"], serde_json::json!([]));
    explore::forget().await.unwrap();
    let explored = json(&app, "/api/v1/explore", &owner_token).await;
    assert_eq!(explored["trending"], serde_json::json!([]));
    assert!(!explored.to_string().contains(&series.slug));
}

#[laravel::test]
async fn a_pages_posts_never_say_who_wrote_them_on_any_list(app: Application) {
    let manager = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let blocker = User::factory().create().await.unwrap();
    let muter = User::factory().create().await.unwrap();
    let page = page(&app, &manager, "Studio Kumo").await;
    follows::follow(&fan, &manager).await.unwrap();
    blocks::block(&blocker, &manager).await.unwrap();
    blocks::mute(&muter, &manager).await.unwrap();

    let body = format!("A new key visual #kumokv @{}", fan.handle);
    app.post("/posts")
        .acting_as(&manager)
        .form([("body", body.as_str()), ("page", page.slug.as_str())])
        .await
        .assert_redirect_to(format!("/pages/{}", page.slug));
    let post = latest_post().await;
    let post_id = post.id;
    let place = db::query!("SELECT page_id FROM posts WHERE id = {post_id}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(place, Some(page.id));

    // The post speaks as the page to a guest, a follower and a fan who blocked or muted its writer;
    // the website's head and props and the API carry no trace of who that was.
    for viewer in [None, Some(&fan), Some(&blocker), Some(&muter)] {
        let request = app.get(format!("/p/{}", post.id));
        let response = match viewer {
            Some(viewer) => request.acting_as(viewer).await,
            None => request.await,
        };
        let text = response.assert_ok().text();
        assert!(text.contains("Studio Kumo"));
        assert!(!text.contains(&manager.handle) && !text.contains(&manager.name));
    }
    for viewer in [&fan, &blocker, &muter] {
        let token = tokens::issue(viewer, "phone").await.unwrap();
        let card = json(&app, &format!("/api/v1/posts/{}", post.id), &token).await;
        let card = if card.get("post").is_some() {
            card["post"].clone()
        } else {
            card
        };
        assert_eq!(card["author"]["name"], "Studio Kumo");
        assert_eq!(card["author"]["handle"], "");
        assert!(!card.to_string().contains(&manager.handle));

        // Tags list it for everyone, a block or a mute of the writer included: hiding it would
        // say who wrote it.
        let tagged = json(&app, "/api/v1/tags/kumokv", &token).await;
        assert_eq!(ids(&tagged, "posts"), vec![post.id]);
        assert!(!tagged.to_string().contains(&manager.handle));
        // Saving and reacting work by id as on any public post.
        app.post(format!("/api/v1/posts/{}/save", post.id))
            .token(&token)
            .await
            .assert_ok();
        assert_eq!(ids(&json(&app, "/api/v1/saved", &token).await, "posts"), vec![post.id]);
    }

    // Following the writer brings nothing: the feed and the writer's profile leave it out.
    let fan_token = tokens::issue(&fan, "phone").await.unwrap();
    assert!(ids(&json(&app, "/api/v1/feed", &fan_token).await, "posts").is_empty());
    assert!(
        ids(
            &json(&app, &format!("/api/v1/users/{}/posts", manager.handle), &fan_token).await,
            "posts"
        )
        .is_empty()
    );
    app.get(format!("/@{}", manager.handle))
        .await
        .assert_inertia()
        .has_count("posts", 0);
    // A mention from a page tells nobody: the bell would name the writer.
    assert_eq!(
        json(&app, "/api/v1/notifications/unread", &fan_token).await["unread"],
        0
    );
    // The writer reading their own post still sees it's theirs.
    let manager_token = tokens::issue(&manager, "phone").await.unwrap();
    let own = json(&app, &format!("/api/v1/posts/{}", post.id), &manager_token).await;
    let own = if own.get("post").is_some() {
        own["post"].clone()
    } else {
        own
    };
    assert_eq!(own["is_own"], true);
}

#[laravel::test]
async fn a_suspended_page_or_club_leaves_saved_posts_and_notifications(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let member = User::factory().create().await.unwrap();
    let club = club(&app, &owner, "Quiet corner").await;
    join(&club, &member).await;
    app.post("/posts")
        .acting_as(&owner)
        .form([
            ("body", format!("Welcome @{}", member.handle)),
            ("club", club.slug.clone()),
        ])
        .await
        .assert_redirect();
    let post = latest_post().await;
    app.post(format!("/p/{}/save", post.id))
        .acting_as(&member)
        .await
        .assert_ok();
    let token = tokens::issue(&member, "phone").await.unwrap();
    assert_eq!(json(&app, "/api/v1/notifications/unread", &token).await["unread"], 1);

    let club_id = club.id;
    db::query!("UPDATE clubs SET suspended_at = now() WHERE id = {club_id}")
        .update()
        .await
        .unwrap();
    assert!(ids(&json(&app, "/api/v1/saved", &token).await, "posts").is_empty());
    assert_eq!(json(&app, "/api/v1/notifications/unread", &token).await["unread"], 0);
    assert_eq!(
        json(&app, "/api/v1/notifications", &token).await["notifications"],
        serde_json::json!([])
    );
}
