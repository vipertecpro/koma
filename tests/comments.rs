mod support;

use app::actions::{comments, watchlist};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

async fn post_by(app: &Application, author: &User, form: &[(&str, &str)]) -> Post {
    app.post("/posts")
        .acting_as(author)
        .form(form.to_vec())
        .await
        .assert_redirect();
    Post::query()
        .order_by(Post::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a post was written")
}

async fn latest_comment() -> Comment {
    Comment::query()
        .order_by(Comment::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a comment was written")
}

async fn counts(post_id: i64) -> i32 {
    Post::find(post_id).await.unwrap().unwrap().comments_count
}

#[laravel::test]
async fn fans_comment_and_the_post_page_loads_comments_after_the_post(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let post = post_by(&app, &author, &[("body", "Which opening is your favourite?")]).await;

    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "  The first one, no contest.\u{202E}  ")])
        .await
        .assert_redirect_to(format!("/p/{}", post.id));
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&author)
        .form([("body", "Agreed!")])
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 2);

    let page = app
        .get(format!("/p/{}", post.id))
        .acting_as(&fan)
        .await
        .assert_inertia();
    page.component("Posts/Show")
        .equals("post.comments_count", 2)
        .missing("discussion")
        .missing("thread")
        .deferred("default", &["discussion"]);

    // Newest first, so a fan sees what they just wrote at the top.
    page.load_deferred_props()
        .await
        .has_count("discussion.comments", 2)
        .equals("discussion.comments.0.body", "Agreed!")
        .equals("discussion.comments.0.is_own", false)
        .equals("discussion.comments.0.can_delete", false)
        .equals("discussion.comments.1.body", "The first one, no contest.")
        .equals("discussion.comments.1.is_own", true)
        .equals("discussion.comments.1.can_delete", true)
        .equals("discussion.next", json!(null));
}

#[laravel::test]
async fn a_comment_needs_words_and_a_post_that_is_still_up(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let post = post_by(&app, &author, &[("body", "Hello")]).await;

    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "   ")])
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "a".repeat(1001).as_str())])
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/p/{}/comments", post.id))
        .form([("body", "Hi")])
        .await
        .assert_redirect_to("/login");

    let id = post.id;
    db::query!("UPDATE posts SET removed_at = now() WHERE id = {id}")
        .update()
        .await
        .unwrap();
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "Hi")])
        .await
        .assert_not_found();
    assert_eq!(counts(post.id).await, 0);
}

#[laravel::test]
async fn replies_join_one_thread_and_the_page_reads_it_further(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let post = post_by(&app, &author, &[("body", "Best fight scene this season?")]).await;
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "The rooftop one")])
        .await
        .assert_redirect();
    let thread = latest_comment().await;

    for n in 1..=3 {
        app.post(format!("/comments/{}/replies", thread.id))
            .acting_as(&author)
            .form([("body", format!("Reply {n}"))])
            .await
            .assert_redirect_to(format!("/p/{}?thread={}", post.id, thread.id));
    }
    // Replying to a reply joins the same thread rather than nesting deeper. The form says which
    // reply the fan had read up to, so the thread reloads from there and the new one is in it.
    let reply = latest_comment().await;
    app.post(format!("/comments/{}/replies?show=1&after={}", reply.id, reply.id))
        .acting_as(&fan)
        .form([("body", "@someone yes!")])
        .await
        .assert_redirect_to(format!("/p/{}?thread={}&after={}&show=1", post.id, thread.id, reply.id));
    assert_eq!(latest_comment().await.parent_id, Some(thread.id));
    assert_eq!(Comment::find(thread.id).await.unwrap().unwrap().replies_count, 4);
    assert_eq!(counts(post.id).await, 5);

    // Under each comment, its first two replies and where the rest begins.
    let page = app.get(format!("/p/{}", post.id)).await.assert_inertia();
    let loaded = page.load_deferred_props().await;
    loaded
        .has_count("discussion.comments", 1)
        .equals("discussion.comments.0.replies_count", 4)
        .has_count("discussion.comments.0.replies", 2)
        .equals("discussion.comments.0.replies.0.body", "Reply 1")
        .equals("discussion.comments.0.replies.1.body", "Reply 2");
    let next = loaded
        .prop("discussion.comments.0.replies_next")
        .unwrap()
        .as_i64()
        .unwrap();

    app.get(format!("/p/{}?thread={}&after={next}", post.id, thread.id))
        .await
        .assert_inertia()
        .reload_only(&["thread"])
        .await
        .equals("thread.thread", thread.id)
        .has_count("thread.replies", 2)
        .equals("thread.replies.0.body", "Reply 3")
        .equals("thread.replies.1.body", "@someone yes!")
        .equals("thread.next", json!(null));

    // A thread from another post, or a reply posing as one, is no thread here.
    app.get(format!("/p/{}?thread={}", post.id, reply.id))
        .await
        .assert_inertia()
        .reload_only(&["thread"])
        .await
        .equals("thread", json!(null));
}

#[laravel::test]
async fn spoilers_in_comments_follow_the_posts_shield(app: Application) {
    let author = User::factory().create().await.unwrap();
    let reader = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    let open = post_by(
        &app,
        &author,
        &[
            ("body", "Episode three thread"),
            ("series", series.slug.as_str()),
            ("episode", "3"),
        ],
    )
    .await;
    app.post(format!("/p/{}/comments", open.id))
        .acting_as(&author)
        .form([("body", "The mentor was the traitor all along"), ("spoiler", "1")])
        .await
        .assert_redirect();

    // A fan who hasn't seen episode three gets the comment without its words.
    let page = app
        .get(format!("/p/{}", open.id))
        .acting_as(&reader)
        .await
        .assert_inertia();
    page.load_deferred_props()
        .await
        .equals("discussion.comments.0.covered", true)
        .equals("discussion.comments.0.body", json!(null));
    assert!(
        !app.get(format!("/api/v1/posts/{}/comments", open.id))
            .token(app::actions::tokens::issue(&reader, "phone").await.unwrap())
            .await
            .text()
            .contains("traitor")
    );

    // Choosing to see spoilers on the page uncovers them; so does catching up.
    app.get(format!("/p/{}?show=1", open.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .equals("discussion.comments.0.covered", false);
    watchlist::mark_watched(&reader, &series, 3).await.unwrap();
    app.get(format!("/p/{}", open.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .equals("discussion.comments.0.body", "The mentor was the traitor all along");

    // Under a covered post, nothing is sent at all.
    let covered = post_by(
        &app,
        &author,
        &[
            ("body", "Episode four ending"),
            ("series", series.slug.as_str()),
            ("episode", "4"),
            ("spoiler", "1"),
        ],
    )
    .await;
    app.post(format!("/p/{}/comments?show=1", covered.id))
        .acting_as(&author)
        .form([("body", "Didn't see that coming")])
        .await
        .assert_redirect_to(format!("/p/{}?show=1", covered.id));
    app.get(format!("/p/{}", covered.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .equals("discussion.comments", json!([]));
}

#[laravel::test]
async fn authors_and_post_owners_delete_comments_and_counts_follow(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let post = post_by(&app, &owner, &[("body", "Rate my watchlist")]).await;
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "Needs more mecha")])
        .await
        .assert_redirect();
    let thread = latest_comment().await;
    for body in ["Seconded", "Thirded"] {
        app.post(format!("/comments/{}/replies", thread.id))
            .acting_as(&stranger)
            .form([("body", body)])
            .await
            .assert_redirect();
    }
    let reply = latest_comment().await;
    assert_eq!(counts(post.id).await, 3);

    app.delete(format!("/comments/{}", thread.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.delete(format!("/comments/{}", reply.id))
        .acting_as(&stranger)
        .await
        .assert_redirect_to(format!("/p/{}", post.id));
    assert_eq!(counts(post.id).await, 2);
    assert_eq!(Comment::find(thread.id).await.unwrap().unwrap().replies_count, 1);

    // The post's owner keeps their own conversation tidy; the thread's replies go with it.
    app.delete(format!("/comments/{}", thread.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 0);
    let left = db::query!("SELECT count(*) FROM comments")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(left, Some(0));
}

#[laravel::test]
async fn staff_remove_and_restore_comments_and_banned_fans_disappear(app: Application) {
    let author = User::factory().create().await.unwrap();
    let mut fan = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let post = post_by(&app, &author, &[("body", "Watch party tonight?")]).await;
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "Free episodes at a bootleg site")])
        .await
        .assert_redirect();
    let comment = latest_comment().await;

    app.get("/desk/comments").acting_as(&fan).await.assert_not_found();
    app.get("/desk/comments")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .component("Desk/Comments/Index")
        .equals("comments.0.id", comment.id);
    app.post(format!("/desk/comments/{}/removal", comment.id))
        .acting_as(&moderator)
        .form([("reason", "Links to an unofficial streaming site.")])
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 0);
    app.get(format!("/p/{}", post.id))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .equals("discussion.comments", json!([]));
    app.post(format!("/comments/{}/replies", comment.id))
        .acting_as(&author)
        .form([("body", "Please don't")])
        .await
        .assert_not_found();
    app.get("/desk/comments?state=removed")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("comments.0.removed.reason", "Links to an unofficial streaming site.");
    let audited = db::query!("SELECT count(*) FROM audit_logs WHERE action = 'comment.removed'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(audited, Some(1));

    app.delete(format!("/desk/comments/{}/removal", comment.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 1);

    update!(fan {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    app.get(format!("/p/{}", post.id))
        .await
        .assert_inertia()
        .load_deferred_props()
        .await
        .equals("discussion.comments", json!([]));
}

#[laravel::test]
async fn the_app_reads_writes_and_deletes_comments(app: Application) {
    let author = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let post = post_by(&app, &author, &[("body", "Sub or dub?")]).await;

    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .await
        .assert_status(401);
    app.post(format!("/api/v1/posts/{}/comments", post.id))
        .token(&token)
        .form([("body", "Sub, always")])
        .await
        .assert_ok()
        .assert_json_path("body", "Sub, always")
        .assert_json_path("is_own", true)
        .assert_json_path("parent_id", json!(null));
    let thread = latest_comment().await;

    app.post(format!("/api/v1/comments/{}/replies", thread.id))
        .token(&token)
        .form([("body", "Unless it's a comedy")])
        .await
        .assert_ok()
        .assert_json_path("parent_id", thread.id);
    let reply = latest_comment().await;

    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("comments.0.id", thread.id)
        .assert_json_path("comments.0.replies.0.id", reply.id)
        .assert_json_path("next", json!(null));
    app.get(format!("/api/v1/comments/{}/replies", thread.id))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("replies.0.body", "Unless it's a comedy");
    app.get(format!("/api/v1/comments/{}/replies", reply.id))
        .token(&token)
        .await
        .assert_not_found();

    app.delete(format!("/api/v1/comments/{}", thread.id))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("deleted", true);
    assert_eq!(counts(post.id).await, 0);
}

/// A thread under a post: a fan's first comment and `replies` replies to it by someone else.
async fn thread_with_replies(app: &Application, post: &Post, replies: usize) -> (Comment, Vec<Comment>) {
    let fan = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&fan)
        .form([("body", "First!")])
        .await
        .assert_redirect();
    let thread = latest_comment().await;
    let mut written = Vec::new();
    for n in 1..=replies {
        app.post(format!("/comments/{}/replies", thread.id))
            .acting_as(&other)
            .form([("body", format!("Reply {n}"))])
            .await
            .assert_redirect();
        written.push(latest_comment().await);
    }

    (thread, written)
}

async fn replies_count(id: i64) -> i32 {
    Comment::find(id).await.unwrap().unwrap().replies_count
}

/// The counts the app keeps match what `koma:recount` works out from the rows.
async fn assert_counts_need_no_repair() {
    for statement in comments::RECOUNT {
        let corrected = db::default_connection_for::<db::sqlx::Postgres>()
            .unwrap()
            .query(statement)
            .update()
            .await
            .unwrap();
        assert_eq!(corrected, 0, "the kept counts drifted: {statement}");
    }
}

#[laravel::test]
async fn the_count_is_what_readers_can_read_through_removals_and_restores(app: Application) {
    let author = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let post = post_by(&app, &author, &[("body", "Opening song ranking")]).await;
    let (thread, replies) = thread_with_replies(&app, &post, 2).await;
    assert_eq!(counts(post.id).await, 3);

    // A removed reply leaves its thread and the post's count.
    app.post(format!("/desk/comments/{}/removal", replies[0].id))
        .acting_as(&moderator)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();
    assert_eq!((counts(post.id).await, replies_count(thread.id).await), (2, 1));
    assert_counts_need_no_repair().await;

    // A removed first comment hides its thread, so its live reply stops counting too.
    app.post(format!("/desk/comments/{}/removal", thread.id))
        .acting_as(&moderator)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 0);
    assert_counts_need_no_repair().await;

    // Restoring the thread brings back what's still live under it, and then the reply.
    app.delete(format!("/desk/comments/{}/removal", thread.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!(counts(post.id).await, 2);
    app.delete(format!("/desk/comments/{}/removal", replies[0].id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!((counts(post.id).await, replies_count(thread.id).await), (3, 2));
    assert_counts_need_no_repair().await;
}

#[laravel::test]
async fn deleting_the_same_reply_twice_counts_it_once(app: Application) {
    let author = User::factory().create().await.unwrap();
    let post = post_by(&app, &author, &[("body", "Best ending?")]).await;
    let (thread, replies) = thread_with_replies(&app, &post, 2).await;

    // Both requests loaded the reply before either deleted it: a double tap, or the reply's author
    // and the post's owner at once.
    comments::delete(&replies[0]).await.unwrap();
    comments::delete(&replies[0]).await.unwrap();
    assert_eq!((counts(post.id).await, replies_count(thread.id).await), (2, 1));
    assert_counts_need_no_repair().await;
}

#[laravel::test]
async fn removed_comments_stay_until_staff_have_reviewed_them(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let post = post_by(&app, &owner, &[("body", "Weekly thread")]).await;
    let (thread, replies) = thread_with_replies(&app, &post, 1).await;
    let reply_author = User::find(replies[0].user_id).await.unwrap().unwrap();
    app.post(format!("/desk/comments/{}/removal", replies[0].id))
        .acting_as(&moderator)
        .form([("reason", "Harassment")])
        .await
        .assert_redirect();

    // Its author can't erase the evidence, and neither can the post's owner by deleting the thread.
    app.delete(format!("/comments/{}", replies[0].id))
        .acting_as(&reply_author)
        .await
        .assert_not_found();
    app.delete(format!("/comments/{}", thread.id))
        .acting_as(&owner)
        .await
        .assert_forbidden();
    let left = db::query!("SELECT count(*) FROM comments")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(left, Some(2));
}

#[laravel::test]
async fn only_someone_at_the_removers_rank_restores_a_comment(app: Application) {
    let author = User::factory().create().await.unwrap();
    let admin = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    support::grant(&moderator, "moderator").await;
    let post = post_by(&app, &author, &[("body", "Theories")]).await;
    let (thread, _) = thread_with_replies(&app, &post, 0).await;
    app.post(format!("/desk/comments/{}/removal", thread.id))
        .acting_as(&admin)
        .form([("reason", "Doxxing")])
        .await
        .assert_redirect();

    app.delete(format!("/desk/comments/{}/removal", thread.id))
        .acting_as(&moderator)
        .await
        .assert_forbidden();
    app.delete(format!("/desk/comments/{}/removal", thread.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Comment::find(thread.id).await.unwrap().unwrap().removed_at.is_none());
}

#[laravel::test]
async fn recount_repairs_counts_edited_by_hand(app: Application) {
    let author = User::factory().create().await.unwrap();
    let post = post_by(&app, &author, &[("body", "Season finale")]).await;
    let (thread, _) = thread_with_replies(&app, &post, 2).await;
    let (post_id, thread_id) = (post.id, thread.id);
    db::query!("UPDATE posts SET comments_count = 40 WHERE id = {post_id}")
        .statement()
        .await
        .unwrap();
    db::query!("UPDATE comments SET replies_count = 0 WHERE id = {thread_id}")
        .statement()
        .await
        .unwrap();

    app.command("koma:recount")
        .await
        .assert_successful()
        .assert_error_output_contains("1 reply counts and 1 comment counts corrected.");
    assert_eq!((counts(post_id).await, replies_count(thread_id).await), (3, 2));
}
