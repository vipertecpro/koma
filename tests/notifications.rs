mod support;

use app::actions::{follows, notifications, posts, tokens};
use app::models::{Character, Comment, Post, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;
use support::{cast_in, series_with_episodes};

async fn publish(app: &Application, author: &User, body: &str) -> Post {
    app.post("/posts")
        .acting_as(author)
        .form([("body", body)])
        .await
        .assert_redirect();
    Post::query().order_by(Post::id.desc()).first().await.unwrap().unwrap()
}

async fn react(app: &Application, fan: &User, post: &Post, kind: &str) {
    app.post(format!("/p/{}/reaction", post.id))
        .acting_as(fan)
        .form([("kind", kind)])
        .await
        .assert_ok();
}

async fn comment(app: &Application, fan: &User, post: &Post, body: &str) -> Comment {
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(fan)
        .form([("body", body)])
        .await
        .assert_redirect();
    Comment::query()
        .order_by(Comment::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap()
}

async fn stored(user: &User) -> i64 {
    let id = user.id;
    db::query!("SELECT count(*) FROM notifications WHERE user_id = {id}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn follows_reactions_comments_and_replies_reach_the_right_fan_in_groups(app: Application) {
    let author = User::factory().create().await.unwrap();
    let aiko = create!(User::factory() { name: "Aiko".to_owned() }).await.unwrap();
    let ren = create!(User::factory() { name: "Ren".to_owned() }).await.unwrap();
    let mio = create!(User::factory() { name: "Mio".to_owned() }).await.unwrap();

    follows::follow(&aiko, &author).await.unwrap();
    follows::follow(&ren, &author).await.unwrap();
    let post = publish(&app, &author, "Episode 5 was everything").await;
    react(&app, &aiko, &post, "doki").await;
    react(&app, &ren, &post, "waku").await;
    // Changing a reaction, or reacting to your own post, tells nobody anything new.
    react(&app, &aiko, &post, "toutoi").await;
    react(&app, &author, &post, "doki").await;
    react(&app, &mio, &post, "doki").await;
    let thread = comment(&app, &aiko, &post, "Agreed, the animation!").await;
    app.post(format!("/comments/{}/replies", thread.id))
        .acting_as(&author)
        .form([("body", "Right? The sakuga")])
        .await
        .assert_redirect();

    let token = tokens::issue(&author, "phone").await.unwrap();
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("notifications", 3)
        .assert_json_path("notifications.0.kind", "comment")
        .assert_json_path("notifications.0.actor.handle", aiko.handle.as_str())
        .assert_json_path("notifications.0.excerpt", "Episode 5 was everything")
        .assert_json_path("notifications.0.url", format!("/p/{}", post.id))
        .assert_json_path("notifications.1.kind", "reaction")
        .assert_json_path("notifications.1.actor.handle", mio.handle.as_str())
        .assert_json_path("notifications.1.others", 2)
        .assert_json_path("notifications.1.summary", "Mio and 2 others reacted to your post")
        .assert_json_path("notifications.2.kind", "follow")
        .assert_json_path("notifications.2.summary", "Ren and 1 other followed you")
        .assert_json_path("notifications.2.url", format!("/@{}/followers", author.handle))
        .assert_json_path("notifications.2.read", false)
        .assert_json_path("next", json!(null));
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 3);

    // The reply went to the thread's starter, with her own words as the excerpt.
    let aiko_token = tokens::issue(&aiko, "phone").await.unwrap();
    app.get("/api/v1/notifications")
        .token(&aiko_token)
        .await
        .assert_json_count_at("notifications", 1)
        .assert_json_path("notifications.0.kind", "reply")
        .assert_json_path("notifications.0.comment_id", thread.id)
        .assert_json_path("notifications.0.excerpt", "Agreed, the animation!");
    assert_eq!(stored(&ren).await, 0);
}

#[laravel::test]
async fn reading_one_or_all_and_a_later_event_opens_a_new_group(app: Application) {
    let author = User::factory().create().await.unwrap();
    let aiko = User::factory().create().await.unwrap();
    let ren = User::factory().create().await.unwrap();
    let post = publish(&app, &author, "Rewatch night").await;
    react(&app, &aiko, &post, "doki").await;
    follows::follow(&aiko, &author).await.unwrap();
    let token = tokens::issue(&author, "phone").await.unwrap();
    let first = db::query!("SELECT min(id) FROM notifications")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap();

    app.post("/api/v1/notifications/read")
        .token(&token)
        .json(json!({ "id": first }))
        .await
        .assert_ok()
        .assert_json_path("unread", 1);
    // Reading it again is fine; someone else's is a 404, the same as one that never was.
    app.post("/notifications/read")
        .acting_as(&author)
        .form([("id", first.to_string())])
        .await
        .assert_json_path("unread", 1);
    app.post("/api/v1/notifications/read")
        .token(tokens::issue(&aiko, "phone").await.unwrap())
        .json(json!({ "id": first }))
        .await
        .assert_not_found();
    app.post("/notifications/read")
        .acting_as(&author)
        .form([("id", "99999999")])
        .await
        .assert_not_found();

    // The read reaction group stays read; a new reactor opens a fresh one at the top.
    react(&app, &ren, &post, "waku").await;
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_json_count_at("notifications", 3)
        .assert_json_path("notifications.0.kind", "reaction")
        .assert_json_path("notifications.0.read", false)
        .assert_json_path("notifications.0.others", 0)
        .assert_json_path("notifications.2.read", true);

    app.post("/notifications/read")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_json_path("unread", 0);
}

#[laravel::test]
async fn only_the_fan_reads_their_notifications(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let suspended = create!(User::factory() { suspended_until: laravel::now().timestamp() + 72.hours() })
        .await
        .unwrap();
    let suspended_token = tokens::issue(&suspended, "phone").await.unwrap();
    follows::follow(&fan, &suspended).await.unwrap();

    app.get("/notifications").await.assert_redirect_to("/login");
    app.get("/notifications/unread").await.assert_redirect_to("/login");
    app.post("/notifications/read").await.assert_redirect_to("/login");
    app.get("/settings/notifications").await.assert_redirect_to("/login");
    app.put("/settings/notifications")
        .form([("kind", "follow"), ("enabled", "false")])
        .await
        .assert_redirect_to("/login");
    app.get("/api/v1/notifications").await.assert_status(401);
    app.get("/api/v1/notifications/unread").await.assert_status(401);
    app.post("/api/v1/notifications/read").await.assert_status(401);
    app.get("/api/v1/notification-settings").await.assert_status(401);
    app.put("/api/v1/notification-settings")
        .json(json!({ "kind": "follow", "enabled": false }))
        .await
        .assert_status(401);
    app.get("/notifications")
        .acting_as(&suspended)
        .await
        .assert_redirect_to("/login");
    app.get("/api/v1/notifications")
        .token(&suspended_token)
        .await
        .assert_status(401);
    app.post("/api/v1/notifications/read")
        .token(&suspended_token)
        .await
        .assert_status(401);
    app.get("/api/v1/notifications/unread")
        .token(&suspended_token)
        .await
        .assert_status(401);
    app.put("/api/v1/notification-settings")
        .token(&suspended_token)
        .json(json!({ "kind": "follow", "enabled": false }))
        .await
        .assert_status(401);

    // The page and the badge carry only the signed-in fan's own.
    app.get("/notifications")
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Notifications")
        .has_count("notifications.data", 0)
        .equals("unread", 0);
    app.get("/settings/notifications")
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Notifications")
        .has_count("settings", 11);
}

#[laravel::test]
async fn a_muted_kind_is_never_stored(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let post = Post::factory().for_(Post::user, &author).create().await.unwrap();

    app.put("/settings/notifications")
        .acting_as(&author)
        .json(json!({ "kind": "reaction", "enabled": false }))
        .await
        .assert_ok()
        .assert_json_path("settings.1", json!({ "kind": "reaction", "enabled": false }));
    app.put("/settings/notifications")
        .acting_as(&author)
        .json(json!({ "kind": "everything", "enabled": false }))
        .await
        .assert_invalid(&["kind"]);

    react(&app, &fan, &post, "doki").await;
    assert_eq!(stored(&author).await, 0);
    follows::follow(&fan, &author).await.unwrap();
    assert_eq!(stored(&author).await, 1);

    app.put("/api/v1/notification-settings")
        .token(tokens::issue(&author, "phone").await.unwrap())
        .json(json!({ "kind": "reaction", "enabled": true }))
        .await
        .assert_json_path("settings.1.enabled", true);
    react(&app, &fan, &post, "waku").await;
    // A change of mind isn't news, even with reactions back on.
    assert_eq!(stored(&author).await, 1);
}

#[laravel::test]
async fn mentions_tell_the_fans_named_and_nobody_else(app: Application) {
    let author = create!(User::factory() { handle: "kaito.writes".to_owned() })
        .await
        .unwrap();
    let aiko = create!(User::factory() { handle: "aiko".to_owned() }).await.unwrap();
    let ren = create!(User::factory() { handle: "ren_s".to_owned() }).await.unwrap();
    let mut banned = create!(User::factory() { handle: "trouble".to_owned() }).await.unwrap();
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();

    let post = publish(
        &app,
        &author,
        "Watching with @aiko and @AIKO again. Not @ghost, not @kaito.writes, not @trouble. Mail ren@ren_s.test",
    )
    .await;
    assert_eq!(stored(&aiko).await, 1);
    assert_eq!(stored(&ren).await, 0);
    assert_eq!(stored(&banned).await, 0);
    assert_eq!(stored(&author).await, 0);

    comment(&app, &ren, &post, "@aiko did you see the ending?").await;
    let token = tokens::issue(&aiko, "phone").await.unwrap();
    // Someone else's words never appear: they might give away an episode Aiko hasn't seen.
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_json_count_at("notifications", 2)
        .assert_json_path("notifications.0.kind", "mention")
        .assert_json_path(
            "notifications.0.summary",
            format!("{} mentioned you in a comment", ren.name),
        )
        .assert_json_path("notifications.0.excerpt", json!(null))
        .assert_json_path(
            "notifications.1.summary",
            format!("{} mentioned you in a post", author.name),
        );
}

#[laravel::test]
async fn removed_posts_and_banned_fans_drop_out_of_the_list_and_the_count(app: Application) {
    let author = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let aiko = User::factory().create().await.unwrap();
    let mut ren = User::factory().create().await.unwrap();
    let first = publish(&app, &author, "First").await;
    let second = publish(&app, &author, "Second").await;
    react(&app, &aiko, &first, "doki").await;
    react(&app, &ren, &second, "doki").await;
    let token = tokens::issue(&author, "phone").await.unwrap();
    let unread = |count: i64| {
        let app = &app;
        let token = token.clone();
        async move {
            app.get("/api/v1/notifications/unread")
                .token(&token)
                .await
                .assert_json_path("unread", count);
        }
    };
    unread(2).await;

    // The group's only fan is banned: it goes from the list and the count.
    update!(ren {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    unread(1).await;
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_json_count_at("notifications", 1)
        .assert_json_path("notifications.0.post_id", first.id);

    // Staff take the post down: its notifications go too, and come back with a restore.
    posts::remove(&staff, &first, "Spam.").await.unwrap();
    unread(0).await;
    posts::restore(&first).await.unwrap();
    unread(1).await;

    // Deleting the post deletes its notifications outright.
    posts::delete(&first).await.unwrap();
    assert_eq!(stored(&author).await, 1);
    unread(0).await;
}

#[laravel::test]
async fn an_oshi_birthday_is_told_once_to_each_fan_who_wants_it(app: Application) {
    let series = series_with_episodes(1, Some(12)).await;
    let character: Character = cast_in(&[&series], 0).await;
    let id = character.id;
    db::query!("UPDATE characters SET birth_month = 12, birth_day = 7 WHERE id = {id}")
        .update()
        .await
        .unwrap();
    let fan = User::factory().create().await.unwrap();
    let quiet = User::factory().create().await.unwrap();
    for user in [&fan, &quiet] {
        app.put(format!("/characters/{}/oshi", character.slug))
            .acting_as(user)
            .await
            .assert_redirect();
    }
    app.put("/settings/notifications")
        .acting_as(&quiet)
        .json(json!({ "kind": "oshi_birthday", "enabled": false }))
        .await
        .assert_ok();

    let today = date(2027, 12, 7);
    assert_eq!(notifications::oshi_birthdays(date(2027, 12, 6)).await.unwrap(), 0);
    assert_eq!(notifications::oshi_birthdays(today).await.unwrap(), 1);
    app.post("/notifications/read").acting_as(&fan).await.assert_ok();
    // Hourly runs, even after the fan read it, tell nobody twice.
    assert_eq!(notifications::oshi_birthdays(today).await.unwrap(), 0);
    assert_eq!(stored(&quiet).await, 0);

    app.get("/api/v1/notifications")
        .token(tokens::issue(&fan, "phone").await.unwrap())
        .await
        .assert_json_path("notifications.0.kind", "oshi_birthday")
        .assert_json_path("notifications.0.actor", json!(null))
        .assert_json_path("notifications.0.character.slug", character.slug.as_str())
        .assert_json_path("notifications.0.url", format!("/characters/{}", character.slug));

    app.travel_to("2028-12-07T03:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    app.command("koma:oshi-birthdays")
        .await
        .assert_successful()
        .assert_error_output_contains("1 fans told");
}

#[laravel::test]
async fn marking_read_more_than_sixty_times_a_minute_is_refused(app: Application) {
    let fan = User::factory().create().await.unwrap();
    app.freeze_time();

    for _ in 0..60 {
        app.post("/notifications/read").acting_as(&fan).await.assert_ok();
    }
    app.post("/notifications/read").acting_as(&fan).await.assert_status(429);

    app.travel(1.minutes());
    app.post("/notifications/read").acting_as(&fan).await.assert_ok();
}

#[laravel::test]
async fn a_notification_about_a_post_the_fan_cannot_open_drops_out(app: Application) {
    let aiko = User::factory().create().await.unwrap();
    let ren = User::factory().create().await.unwrap();
    let mio = User::factory().create().await.unwrap();
    let mut kai = User::factory().create().await.unwrap();
    let post = publish(&app, &aiko, "Episode 3 thoughts").await;
    let rens = comment(&app, &ren, &post, "Loved it").await;
    app.post(format!("/@{}/block", ren.handle))
        .acting_as(&aiko)
        .await
        .assert_redirect();

    // Mio mentions Ren under Aiko's post, and replies to Ren's older comment there. Both are
    // stored, but Aiko's post is a 404 for Ren, so neither is listed or counted (Fable N4).
    comment(&app, &mio, &post, &format!("@{} look", ren.handle)).await;
    app.post(format!("/comments/{}/replies", rens.id))
        .acting_as(&mio)
        .form([("body", "Same here")])
        .await
        .assert_redirect();
    assert_eq!(stored(&ren).await, 2);
    app.get(format!("/p/{}", post.id))
        .acting_as(&ren)
        .await
        .assert_not_found();
    let token = tokens::issue(&ren, "phone").await.unwrap();
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 0);
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_json_count_at("notifications", 0);

    // Under a post whose author is later banned, the same.
    let kais = publish(&app, &kai, "Kai's take").await;
    comment(&app, &mio, &kais, &format!("@{} this one", ren.handle)).await;
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 1);
    update!(kai {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    app.get("/api/v1/notifications/unread")
        .token(&token)
        .await
        .assert_json_path("unread", 0);
    app.get("/api/v1/notifications")
        .token(&token)
        .await
        .assert_json_count_at("notifications", 0);
}
