mod support;

use app::actions::follows;
use app::actions::watchlist::{self, Status};
use app::models::User;
use laravel::db;
use laravel::testing::prelude::*;

async fn befriend(a: &User, b: &User) {
    follows::follow(a, b).await.unwrap();
    follows::follow(b, a).await.unwrap();
}

#[laravel::test]
async fn friends_are_people_who_follow_each_other(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let fan_of_fan = User::factory().create().await.unwrap();
    let idol = User::factory().create().await.unwrap();
    befriend(&fan, &friend).await;
    follows::follow(&fan_of_fan, &fan).await.unwrap();
    follows::follow(&fan, &idol).await.unwrap();

    app.get("/friends")
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Friends/Index")
        .equals("count", 1)
        .has_count("friends", 1)
        .equals("friends.0.handle", friend.handle.as_str())
        .missing("friends.0.email");

    // Unfollowing ends the friendship; the other follow stays.
    follows::unfollow(&friend, &fan).await.unwrap();
    app.get("/friends")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("count", 0)
        .has_count("friends", 0);
}

#[laravel::test]
async fn a_banned_friend_disappears_from_the_list(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    befriend(&fan, &friend).await;
    let id = friend.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {id}")
        .update()
        .await
        .unwrap();

    app.get("/friends")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("count", 0)
        .has_count("friends", 0);
}

#[laravel::test]
async fn suggestions_come_from_friends_then_shared_series(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let [a, b] = [
        User::factory().create().await.unwrap(),
        User::factory().create().await.unwrap(),
    ];
    let popular = User::factory().create().await.unwrap();
    let followed = User::factory().create().await.unwrap();
    let watcher = User::factory().create().await.unwrap();
    befriend(&fan, &a).await;
    befriend(&fan, &b).await;
    for friend in [&a, &b] {
        follows::follow(friend, &popular).await.unwrap();
        follows::follow(friend, &followed).await.unwrap();
    }
    follows::follow(&fan, &followed).await.unwrap();

    let series = support::series_with_episodes(3, Some(30)).await;
    watchlist::save(&fan, &series, Status::Watching, 1, None).await.unwrap();
    watchlist::save(&watcher, &series, Status::Watching, 2, None)
        .await
        .unwrap();

    let page = app.get("/friends").acting_as(&fan).await.assert_inertia();
    page.missing("suggestions").deferred("default", &["suggestions"]);
    page.load_deferred_props()
        .await
        .has_count("suggestions", 2)
        .equals("suggestions.0.person.handle", popular.handle.as_str())
        .equals("suggestions.0.reason.kind", "friends")
        .equals("suggestions.0.reason.count", 2)
        .equals("suggestions.1.person.handle", watcher.handle.as_str())
        .equals("suggestions.1.reason.kind", "watching")
        .equals("suggestions.1.reason.slug", series.slug.as_str());
}

#[laravel::test]
async fn friends_need_an_account_and_only_ever_show_your_own(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let their_friend = User::factory().create().await.unwrap();
    befriend(&other, &their_friend).await;

    app.get("/friends").await.assert_redirect_to("/login");
    app.get("/api/v1/me/friends").await.assert_status(401);
    app.get("/api/v1/me/suggestions").await.assert_status(401);

    // There is no way to ask /friends for someone else's list: it always reads the signed-in fan.
    app.get(format!("/friends?user={}", other.id))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .has_count("friends", 0);
}

#[laravel::test]
async fn a_profile_shows_its_friends_and_the_app_reads_them(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    befriend(&fan, &friend).await;

    app.get(format!("/@{}/friends", fan.handle))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profiles/Connections")
        .equals("direction", "friends")
        .equals("friends_count", 1)
        .equals("people.0.handle", friend.handle.as_str());

    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    app.get("/api/v1/me/friends")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("count", 1)
        .assert_json_path("data.0.handle", friend.handle.as_str());
    app.get(format!("/api/v1/users/{}/friends", friend.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.handle", fan.handle.as_str());
    app.get("/api/v1/me/suggestions")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    let id = fan.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {id}")
        .update()
        .await
        .unwrap();
    app.get(format!("/@{}/friends", fan.handle)).await.assert_not_found();
}
