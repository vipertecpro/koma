mod support;

use app::actions::comments::{self, CommentForm};
use app::actions::watchlist::{self, Status};
use app::actions::{posts, tokens};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

/// Publishes through the website, so tags are read the way a fan's post is.
async fn publish(app: &Application, author: &User, body: &str) -> Post {
    app.post("/posts")
        .acting_as(author)
        .form([("body", body)])
        .await
        .assert_redirect();
    Post::query().order_by(Post::id.desc()).first().await.unwrap().unwrap()
}

async fn tag_count(name: &str) -> Option<i32> {
    db::query!("SELECT posts_count FROM hashtags WHERE name = {name}")
        .scalar::<i32>()
        .await
        .unwrap()
}

async fn audited(action: &str) -> i64 {
    db::query!("SELECT count(*) FROM audit_logs WHERE action = {action}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn reacting_changing_and_taking_back_move_the_counts_exactly_once(app: Application) {
    let author = User::factory().create().await.unwrap();
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let post = publish(&app, &author, "Episode 5 was everything").await;
    let url = format!("/p/{}/reaction", post.id);

    app.post(&url)
        .acting_as(&me)
        .form([("kind", "doki")])
        .await
        .assert_ok()
        .assert_json_path("mine", "doki")
        .assert_json_path("counts", json!([{ "kind": "doki", "count": 1 }]));
    // A double tap changes nothing.
    app.post(&url)
        .acting_as(&me)
        .form([("kind", "doki")])
        .await
        .assert_json_path("counts.0.count", 1);
    app.post(&url)
        .acting_as(&friend)
        .form([("kind", "doki")])
        .await
        .assert_json_path("counts.0.count", 2);
    // Changing my mind moves one count to the other kind; zeros aren't sent.
    app.post(&url)
        .acting_as(&me)
        .form([("kind", "toutoi")])
        .await
        .assert_json_path("mine", "toutoi")
        .assert_json_path(
            "counts",
            json!([{ "kind": "doki", "count": 1 }, { "kind": "toutoi", "count": 1 }]),
        );

    app.delete(&url)
        .acting_as(&me)
        .await
        .assert_ok()
        .assert_json_path("mine", json!(null))
        .assert_json_path("counts", json!([{ "kind": "doki", "count": 1 }]));
    app.delete(&url)
        .acting_as(&me)
        .await
        .assert_json_path("counts.0.count", 1);

    // Every card carries the counts and the reader's own reaction, and only theirs.
    let token = tokens::issue(&friend, "phone").await.unwrap();
    app.get(format!("/api/v1/posts/{}", post.id))
        .token(&token)
        .await
        .assert_json_path("my_reaction", "doki")
        .assert_json_path("saved", false)
        .assert_json_path("reactions", json!([{ "kind": "doki", "count": 1 }]));
    let mine = tokens::issue(&me, "phone").await.unwrap();
    app.get(format!("/api/v1/posts/{}", post.id))
        .token(&mine)
        .await
        .assert_json_path("my_reaction", json!(null));

    // koma:recount finds nothing to fix after all that.
    app.command("koma:recount")
        .await
        .assert_successful()
        .assert_error_output_contains("0 reaction counts and 0 hashtag counts corrected.");
}

#[laravel::test]
async fn only_the_six_reactions_are_accepted(app: Application) {
    let me = User::factory().create().await.unwrap();
    let post = Post::factory().create().await.unwrap();
    let token = tokens::issue(&me, "phone").await.unwrap();

    app.post(format!("/api/v1/posts/{}/reaction", post.id))
        .token(&token)
        .json(json!({ "kind": "like" }))
        .await
        .assert_invalid(&["kind"]);
    app.post(format!("/api/v1/posts/{}/reaction", post.id))
        .token(&token)
        .json(json!({ "kind": "gogogo" }))
        .await
        .assert_ok()
        .assert_json_path("mine", "gogogo");
}

#[laravel::test]
async fn nobody_reacts_to_or_saves_what_they_cannot_see(app: Application) {
    let me = User::factory().create().await.unwrap();
    let mut banned = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let removed = Post::factory().create().await.unwrap();
    posts::remove(&staff, &removed, "Spam").await.unwrap();
    let by_banned = Post::factory().for_(Post::user, &banned).create().await.unwrap();
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    let token = tokens::issue(&me, "phone").await.unwrap();

    for post in [&removed, &by_banned] {
        app.post(format!("/p/{}/reaction", post.id))
            .acting_as(&me)
            .form([("kind", "doki")])
            .await
            .assert_not_found();
        app.post(format!("/api/v1/posts/{}/save", post.id))
            .token(&token)
            .await
            .assert_not_found();
    }
    app.post("/p/999999/reaction")
        .acting_as(&me)
        .form([("kind", "doki")])
        .await
        .assert_not_found();

    // Guests and suspended fans get no further than the door.
    let post = Post::factory().create().await.unwrap();
    let suspended = create!(User::factory() { suspended_until: laravel::now().timestamp() + 72.hours() })
        .await
        .unwrap();
    let suspended_token = tokens::issue(&suspended, "phone").await.unwrap();
    app.post(format!("/p/{}/reaction", post.id))
        .form([("kind", "doki")])
        .await
        .assert_redirect_to("/login");
    app.post(format!("/p/{}/save", post.id))
        .await
        .assert_redirect_to("/login");
    app.get("/saved").await.assert_redirect_to("/login");
    app.post(format!("/api/v1/posts/{}/reaction", post.id))
        .json(json!({ "kind": "doki" }))
        .await
        .assert_status(401);
    app.post(format!("/p/{}/reaction", post.id))
        .acting_as(&suspended)
        .form([("kind", "doki")])
        .await
        .assert_redirect_to("/login");
    app.post(format!("/api/v1/posts/{}/save", post.id))
        .token(&suspended_token)
        .await
        .assert_status(401);
    app.get("/api/v1/saved")
        .token(&suspended_token)
        .await
        .assert_status(401);

    let reactions = db::query!("SELECT count(*) FROM post_reactions")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(reactions, Some(0));
}

#[laravel::test]
async fn comment_reactions_follow_the_thread_they_are_in(app: Application) {
    let author = User::factory().create().await.unwrap();
    let me = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let post = Post::factory().for_(Post::user, &author).create().await.unwrap();
    let form = |body: &str| CommentForm {
        body: body.to_owned(),
        spoiler: false,
    };
    let thread_id = comments::write(&author, post.id, None, form("First")).await.unwrap().id;
    let thread = Comment::find(thread_id).await.unwrap().unwrap();
    let reply_id = comments::write(&author, post.id, Some(&thread), form("Reply"))
        .await
        .unwrap()
        .id;

    app.post(format!("/comments/{reply_id}/reaction"))
        .acting_as(&me)
        .form([("kind", "www")])
        .await
        .assert_ok()
        .assert_json_path("counts", json!([{ "kind": "www", "count": 1 }]));
    let token = tokens::issue(&me, "phone").await.unwrap();
    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .token(&token)
        .await
        .assert_json_path("comments.0.replies.0.my_reaction", "www")
        .assert_json_path("comments.0.replies.0.reactions.0.count", 1);

    // Once the thread is taken down, its replies can't be reacted to either.
    comments::remove(&staff, &thread, "Off topic").await.unwrap();
    app.post(format!("/api/v1/comments/{reply_id}/reaction"))
        .token(&token)
        .json(json!({ "kind": "doki" }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn saved_posts_are_private_and_newest_saved_first(app: Application) {
    let me = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let older = Post::factory().create().await.unwrap();
    let newer = Post::factory().create().await.unwrap();
    let token = tokens::issue(&me, "phone").await.unwrap();
    let other_token = tokens::issue(&other, "phone").await.unwrap();

    // Saved newest first by when they were saved, not when they were posted.
    app.post(format!("/p/{}/save", newer.id))
        .acting_as(&me)
        .await
        .assert_json_path("saved", true);
    app.post(format!("/api/v1/posts/{}/save", older.id))
        .token(&token)
        .await
        .assert_ok();
    app.post(format!("/api/v1/posts/{}/save", older.id))
        .token(&token)
        .await
        .assert_ok();
    app.post(format!("/api/v1/posts/{}/save", older.id))
        .token(&other_token)
        .await
        .assert_ok();

    app.get("/api/v1/saved")
        .token(&token)
        .await
        .assert_json_count_at("posts", 2)
        .assert_json_path("posts.0.id", older.id)
        .assert_json_path("posts.0.saved", true)
        .assert_json_path("posts.1.id", newer.id);
    app.get("/api/v1/saved")
        .token(&other_token)
        .await
        .assert_json_count_at("posts", 1)
        .assert_json_path("posts.0.id", older.id);
    // My saving it says nothing to anyone else.
    app.get(format!("/api/v1/posts/{}", newer.id))
        .token(&other_token)
        .await
        .assert_json_path("saved", false);
    app.get("/saved")
        .acting_as(&me)
        .await
        .assert_inertia()
        .component("Saved")
        .has_count("saved.data", 2);

    // A post taken down leaves the list; unsaving tidies it for good.
    posts::remove(&staff, &older, "Spam").await.unwrap();
    app.get("/api/v1/saved")
        .token(&token)
        .await
        .assert_json_count_at("posts", 1);
    app.delete(format!("/api/v1/posts/{}/save", older.id))
        .token(&token)
        .await
        .assert_json_path("saved", false);
    app.delete(format!("/p/{}/save", newer.id))
        .acting_as(&me)
        .await
        .assert_ok();
    app.get("/api/v1/saved")
        .token(&token)
        .await
        .assert_json_count_at("posts", 0);
}

#[laravel::test]
async fn tags_are_read_on_publish_and_counted_exactly(app: Application) {
    let author = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();

    let first = publish(
        &app,
        &author,
        "Rewatching #Frieren with friends #推しの子 C# https://x.test/#frieren",
    )
    .await;
    let second = publish(&app, &author, "#frieren again").await;
    assert_eq!(tag_count("frieren").await, Some(2));
    assert_eq!(tag_count("推しの子").await, Some(1));
    assert_eq!(tag_count("c").await, None);

    posts::remove(&staff, &second, "Spam").await.unwrap();
    assert_eq!(tag_count("frieren").await, Some(1));
    posts::restore(&second).await.unwrap();
    assert_eq!(tag_count("frieren").await, Some(2));

    posts::delete(&first).await.unwrap();
    assert_eq!(tag_count("frieren").await, Some(1));
    assert_eq!(tag_count("推しの子").await, Some(0));
    // Deleting a removed post doesn't take it off twice.
    posts::remove(&staff, &second, "Spam").await.unwrap();
    posts::delete(&second).await.unwrap();
    assert_eq!(tag_count("frieren").await, Some(0));
}

#[laravel::test]
async fn a_tags_page_shows_its_posts_through_the_feeds_shield(app: Application) {
    let author = User::factory().create().await.unwrap();
    let me = User::factory().create().await.unwrap();
    let mut banned = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    watchlist::save(&me, &series, Status::Watching, 1, None).await.unwrap();

    let plain = publish(&app, &author, "#Frieren is lovely").await;
    let removed = publish(&app, &author, "#frieren spam").await;
    posts::remove(&staff, &removed, "Spam").await.unwrap();
    publish(&app, &banned, "#frieren from someone banned").await;
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    // Not marked as a spoiler, but about an episode I haven't watched: covered here, as at home.
    app.post("/posts")
        .acting_as(&author)
        .form([
            ("body", "#frieren what an ending"),
            ("series", series.slug.as_str()),
            ("episode", "3"),
        ])
        .await
        .assert_redirect();
    let about_episode = Post::query().order_by(Post::id.desc()).first().await.unwrap().unwrap();

    let token = tokens::issue(&me, "phone").await.unwrap();
    app.get("/api/v1/tags/Frieren")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("tag.name", "frieren")
        .assert_json_path("tag.posts_count", 3)
        .assert_json_count_at("posts", 2)
        .assert_json_path("posts.0.id", about_episode.id)
        .assert_json_path("posts.0.covered", true)
        .assert_json_path("posts.0.body", json!(null))
        .assert_json_path("posts.1.id", plain.id);

    // Anyone may read a tag's page; a guest's shield covers what they can't have watched.
    app.get("/tags/frieren")
        .await
        .assert_inertia()
        .component("Tags/Show")
        .equals("tag.name", "frieren")
        .has_count("posts.data", 2)
        .equals("posts.data.0.covered", true);
    app.get(format!("/tags/{}", "%E6%8E%A8%E3%81%97"))
        .await
        .assert_not_found();
    app.get("/tags/12").await.assert_not_found();
    app.get(format!("/tags/{}", "a".repeat(60))).await.assert_not_found();
    app.get("/api/v1/tags/frieren").await.assert_status(401);
}

#[laravel::test]
async fn staff_hide_tags_with_a_reason_and_it_is_audited(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let support_staff = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&support_staff, "support").await;
    support::grant(&moderator, "moderator").await;
    publish(&app, &author, "#abuse and #fine").await;
    let id = db::query!("SELECT id FROM hashtags WHERE name = 'abuse'")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap();

    app.get("/desk/tags").acting_as(&fan).await.assert_not_found();
    app.get("/desk/tags").acting_as(&support_staff).await.assert_forbidden();
    app.post(format!("/desk/tags/{id}/hiding"))
        .acting_as(&support_staff)
        .form([("reason", "Abusive")])
        .await
        .assert_forbidden();
    app.get("/desk/tags?q=%23ab")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .component("Desk/Tags/Index")
        .has_count("tags", 1)
        .equals("tags.0.name", "abuse");

    app.post(format!("/desk/tags/{id}/hiding"))
        .acting_as(&moderator)
        .form([("reason", "")])
        .await
        .assert_invalid(&["reason"]);
    app.post(format!("/desk/tags/{id}/hiding"))
        .acting_as(&moderator)
        .form([("reason", "Abusive")])
        .await
        .assert_redirect();
    app.post(format!("/desk/tags/{id}/hiding"))
        .acting_as(&moderator)
        .form([("reason", "Again")])
        .await
        .assert_redirect();
    assert_eq!(audited("tag.hidden").await, 1);

    // Hidden reads exactly like unknown, on both doors.
    app.get("/tags/abuse").await.assert_not_found();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    app.get("/api/v1/tags/abuse").token(&token).await.assert_not_found();
    app.get("/tags/fine").await.assert_ok();
    app.get("/desk/tags?state=hidden")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .has_count("tags", 1)
        .equals("tags.0.hidden.reason", "Abusive");

    app.delete(format!("/desk/tags/{id}/hiding"))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!(audited("tag.shown").await, 1);
    app.get("/tags/abuse").await.assert_ok();
}

#[laravel::test]
async fn reacting_more_than_sixty_times_a_minute_is_refused(app: Application) {
    let me = User::factory().create().await.unwrap();
    let post = Post::factory().create().await.unwrap();
    let url = format!("/p/{}/reaction", post.id);
    app.freeze_time();

    for n in 0..60 {
        let kind = ["doki", "waku"][n % 2];
        app.post(&url).acting_as(&me).form([("kind", kind)]).await.assert_ok();
    }
    app.post(&url)
        .acting_as(&me)
        .form([("kind", "doki")])
        .await
        .assert_status(429);

    app.travel(1.minutes());
    app.post(&url).acting_as(&me).form([("kind", "doki")]).await.assert_ok();
}
