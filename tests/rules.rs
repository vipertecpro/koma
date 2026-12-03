mod support;

use app::actions::{rules, tokens};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

async fn fan() -> User {
    User::factory().create().await.unwrap()
}

async fn staff(role: &str) -> User {
    let user = fan().await;
    support::grant(&user, role).await;
    user
}

/// A rule written straight to the table, as the rules page would store it.
async fn rule(kind: &str, pattern: &str, action: &str) -> i64 {
    let pattern = rules::normalise(kind, pattern).unwrap();
    db::query!("INSERT INTO rules (kind, pattern, action) VALUES ({kind}, {pattern}, {action}) RETURNING id")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap()
}

async fn latest_post() -> Option<Post> {
    Post::query().order_by(Post::id.desc()).first().await.unwrap()
}

async fn latest_comment() -> Option<Comment> {
    Comment::query().order_by(Comment::id.desc()).first().await.unwrap()
}

async fn post_by(app: &Application, author: &User, body: &str) -> Post {
    app.post("/posts")
        .acting_as(author)
        .form([("body", body)])
        .await
        .assert_redirect();
    latest_post().await.expect("a post was written")
}

async fn held(table: &str, id: i64) -> bool {
    let query = match table {
        "posts" => db::query!("SELECT held FROM posts WHERE id = {id}"),
        _ => db::query!("SELECT held FROM comments WHERE id = {id}"),
    };
    query.scalar::<bool>().await.unwrap().unwrap_or(false)
}

async fn open_holds(target_type: &str, target_id: i64) -> i64 {
    db::query!(
        "SELECT count(*) FROM reports WHERE held AND status = 'open' AND reporter_id IS NULL \
         AND target_type = {target_type} AND target_id = {target_id}"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap_or(0)
}

async fn audited(action: &str, rule_id: i64) -> i64 {
    db::query!(
        "SELECT count(*) FROM audit_logs WHERE action = {action} AND subject_type = 'rule' AND subject_id = {rule_id}"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap_or(0)
}

#[laravel::test]
async fn refusals_say_what_to_change_on_the_website_and_in_the_app(app: Application) {
    let disk = storage::fake("public").unwrap();
    rule("word", "Zakoslur", "refuse").await;
    rule("word", "ass", "refuse").await;
    rule("link", "https://www.Pirate-Streams.example/watch", "refuse").await;
    // Posting allows five a minute, so the attempts are spread over a few fans.
    let (ayu, ben, cho, dai) = (fan().await, fan().await, fan().await, fan().await);
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    let open = post_by(&app, &ben, "What did everyone think?").await;

    // Whole words, in any case and in full-width letters, on the website and in the app.
    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "you ZAKOSLUR")])
        .await
        .assert_invalid(&["body"]);
    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "ｚａｋｏｓｌｕｒ!")])
        .await
        .assert_invalid(&["body"]);
    app.post("/api/v1/posts")
        .token(&token)
        .form([("body", "zakoslur")])
        .await
        .assert_invalid_messages(&[("body", "Koma doesn't allow “zakoslur”. Take it out and try again.")]);
    // A word inside another isn't caught.
    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "A classic episode")])
        .await
        .assert_redirect();

    // Sites: any address on them, and the subdomains, but not a site that only ends the same.
    for body in [
        "watch at http://WWW.pirate-streams.example/ep1",
        "pirate-streams.example/ep1",
        "cdn.pirate-streams.example",
    ] {
        app.post("/posts")
            .acting_as(&cho)
            .form([("body", body)])
            .await
            .assert_invalid(&["body"]);
    }
    app.post("/posts")
        .acting_as(&cho)
        .form([("body", "not-pirate-streams.example is fine")])
        .await
        .assert_redirect();

    // Comments and replies, on both doors.
    app.post(format!("/p/{}/comments", open.id))
        .acting_as(&ayu)
        .form([("body", "you ass")])
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/api/v1/posts/{}/comments", open.id))
        .token(&token)
        .json(json!({ "body": "zakoslur" }))
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/p/{}/comments", open.id))
        .acting_as(&ayu)
        .form([("body", "Loved it")])
        .await
        .assert_redirect();
    let thread = latest_comment().await.unwrap();
    app.post(format!("/comments/{}/replies", thread.id))
        .acting_as(&ben)
        .form([("body", "pirate-streams.example has it")])
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/api/v1/comments/{}/replies", thread.id))
        .token(&token)
        .json(json!({ "body": "ZAKOSLUR" }))
        .await
        .assert_invalid(&["body"]);

    // A picture's description is read too.
    app.post("/api/v1/posts")
        .token(tokens::issue(&dai, "phone").await.unwrap())
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "My sketch"), ("alts[]", "more at pirate-streams.example")])
        .await
        .assert_invalid(&["body"]);
    disk.assert_missing("posts").await;

    // Nothing refused was kept, and comments were counted only once.
    let written =
        db::query!("SELECT count(*) FROM posts WHERE body ILIKE '%zakoslur%' OR body ILIKE '%pirate-streams%'")
            .scalar::<i64>()
            .await
            .unwrap()
            .unwrap_or(0);
    assert_eq!(written, 1, "only the look-alike site was posted");
    assert_eq!(Post::find(open.id).await.unwrap().unwrap().comments_count, 1);
}

#[laravel::test]
async fn spoiler_keywords_only_ask_for_the_switch(app: Application) {
    rule("spoiler", "Gojo dies", "refuse").await;
    let ayu = fan().await;

    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "I can't believe gojo  dies")])
        .await
        .assert_invalid(&["body"]);
    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "I can't believe gojo dies"), ("spoiler", "1")])
        .await
        .assert_redirect();
    let spoiler_post = latest_post().await.unwrap();
    let open = post_by(&app, &ayu, "Episode thread").await;

    // Under a spoiler post the comment is behind the post's shield already.
    app.post(format!("/p/{}/comments", spoiler_post.id))
        .acting_as(&ayu)
        .form([("body", "gojo dies and I'm not ok")])
        .await
        .assert_redirect();
    app.post(format!("/p/{}/comments", open.id))
        .acting_as(&ayu)
        .form([("body", "gojo dies and I'm not ok")])
        .await
        .assert_invalid(&["body"]);
    app.post(format!("/p/{}/comments", open.id))
        .acting_as(&ayu)
        .form([("body", "gojo dies and I'm not ok"), ("spoiler", "1")])
        .await
        .assert_redirect();
}

#[laravel::test]
async fn a_held_post_waits_hidden_until_a_moderator_lets_it_up(app: Application) {
    let rule_id = rule("link", "cheap-followers.example", "hold").await;
    let (ayu, ben) = (fan().await, fan().await);
    let ben_token = tokens::issue(&ben, "phone").await.unwrap();

    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", "Grow fast: cheap-followers.example")])
        .await
        .assert_session_has("status", rules::HELD_MESSAGE);
    let post = latest_post().await.unwrap();
    assert!(held("posts", post.id).await);
    assert_eq!(open_holds("post", post.id).await, 1);
    #[derive(db::FromRow)]
    struct Hold {
        reason: String,
        note: String,
        rule_id: Option<i64>,
    }
    let post_id = post.id;
    let hold = db::query!("SELECT reason, note, rule_id FROM reports WHERE target_id = {post_id} AND held")
        .select_one_as::<Hold>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!((hold.reason.as_str(), hold.rule_id), ("spam", Some(rule_id)));
    assert!(hold.note.contains("cheap-followers.example"));

    // Only its author sees it, and is told it's held, not removed; nobody else finds it anywhere.
    let page = format!("/p/{}", post.id);
    app.get(&page)
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .equals("post.removed.held", true);
    app.get(&page).await.assert_not_found();
    app.get(&page).acting_as(&ben).await.assert_not_found();
    app.get(format!("/api/v1/posts/{}", post.id))
        .token(&ben_token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/users/{}/posts", ayu.handle))
        .token(&ben_token)
        .await
        .assert_json_count_at("posts", 0);
    let fan_page = app.get(format!("/@{}", ayu.handle)).acting_as(&ben).await;
    assert!(
        !fan_page.text().contains("cheap-followers"),
        "a held post showed on the profile"
    );

    // It waits on the Proof desk, marked as the rules' and not a fan's.
    let moderator = staff("moderator").await;
    app.get("/desk/proofs")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("queue.0.target_id", post.id)
        .equals("queue.0.held", true);
    app.get(format!("/desk/proofs/post/{}", post.id))
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("case.held", true)
        .equals("case.reports.0.held", true);

    // Dismissing lets it up for everyone, and closes the hold.
    app.post(format!("/desk/proofs/post/{}/decision", post.id))
        .acting_as(&moderator)
        .form([("outcome", "dismissed"), ("reason", "A friend's shop, fine")])
        .await
        .assert_redirect();
    assert!(!held("posts", post.id).await);
    assert_eq!(open_holds("post", post.id).await, 0);
    app.get(&page).acting_as(&ben).await.assert_ok();
    app.get(format!("/api/v1/users/{}/posts", ayu.handle))
        .token(&ben_token)
        .await
        .assert_json_count_at("posts", 1);
}

#[laravel::test]
async fn a_held_posts_pictures_stay_off_the_public_disk_until_it_goes_up(app: Application) {
    let (public, private) = (storage::fake("public").unwrap(), storage::fake("local").unwrap());
    rule("word", "freeeps", "hold").await;
    let ayu = fan().await;
    let token = tokens::issue(&ayu, "phone").await.unwrap();

    app.post("/api/v1/posts")
        .token(&token)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "freeeps"), ("alts[]", "A sketch")])
        .await
        .assert_ok()
        .assert_json_path("removed.held", true)
        .assert_json_path("pictures", json!([]));
    let post = latest_post().await.unwrap();
    let post_id = post.id;
    let path = db::query!("SELECT path FROM post_images WHERE post_id = {post_id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    public.assert_missing(&path).await;
    private.assert_exists(&path).await;

    let moderator = staff("moderator").await;
    app.post(format!("/desk/proofs/post/{post_id}/decision"))
        .acting_as(&moderator)
        .form([("outcome", "dismissed"), ("reason", "Fine")])
        .await
        .assert_redirect();
    public.assert_exists(&path).await;
    private.assert_missing(&path).await;
}

#[laravel::test]
async fn removing_a_held_post_keeps_it_down_with_the_moderators_reason(app: Application) {
    rule("word", "freeeps", "hold").await;
    let ayu = fan().await;
    let post = post_by(&app, &ayu, "freeeps here").await;
    let moderator = staff("moderator").await;

    app.post(format!("/desk/proofs/post/{}/decision", post.id))
        .acting_as(&moderator)
        .form([("outcome", "removed"), ("reason", "Piracy")])
        .await
        .assert_redirect();
    #[derive(db::FromRow)]
    struct Removed {
        removed_by: Option<i64>,
        removal_reason: Option<String>,
    }
    let post_id = post.id;
    let removed = db::query!("SELECT removed_by, removal_reason FROM posts WHERE id = {post_id}")
        .select_one_as::<Removed>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (removed.removed_by, removed.removal_reason.as_deref()),
        (Some(moderator.id), Some("Piracy"))
    );
    assert!(!held("posts", post.id).await);
    app.get(format!("/p/{}", post.id))
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .equals("post.removed.held", false)
        .equals("post.removed.reason", "Piracy");
    app.get("/settings/safety")
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .equals("decisions.0.outcome", "removed");
}

#[laravel::test]
async fn held_comments_are_counted_only_once_let_up(app: Application) {
    rule("word", "freeeps", "hold").await;
    let (ayu, ben) = (fan().await, fan().await);
    let (ayu_token, ben_token) = (
        tokens::issue(&ayu, "phone").await.unwrap(),
        tokens::issue(&ben, "phone").await.unwrap(),
    );
    let post = post_by(&app, &ben, "Episode thread").await;

    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&ayu)
        .form([("body", "freeeps in my bio")])
        .await
        .assert_session_has("status", rules::HELD_MESSAGE);
    let comment = latest_comment().await.unwrap();
    assert!(held("comments", comment.id).await);
    assert_eq!(Post::find(post.id).await.unwrap().unwrap().comments_count, 0);

    // The app gets the held comment back for its author, marked held; nobody else sees it.
    app.post(format!("/api/v1/posts/{}/comments", post.id))
        .token(&ayu_token)
        .json(json!({ "body": "FREEEPS again" }))
        .await
        .assert_ok()
        .assert_json_path("removed.held", true);
    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .token(&ben_token)
        .await
        .assert_json_count_at("comments", 0);
    app.get(format!("/api/v1/comments/{}/replies", comment.id))
        .token(&ben_token)
        .await
        .assert_not_found();
    // Its author can't reply under it while it's held.
    app.post(format!("/comments/{}/replies", comment.id))
        .acting_as(&ayu)
        .form([("body", "bump")])
        .await
        .assert_not_found();

    // A warning lets it up and counts it; the second hold stays held.
    let moderator = staff("moderator").await;
    app.post(format!("/desk/proofs/comment/{}/decision", comment.id))
        .acting_as(&moderator)
        .form([("outcome", "warned"), ("reason", "Please don't advertise")])
        .await
        .assert_redirect();
    assert!(!held("comments", comment.id).await);
    assert_eq!(Post::find(post.id).await.unwrap().unwrap().comments_count, 1);
    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .token(&ben_token)
        .await
        .assert_json_count_at("comments", 1);

    // Removing the other from The Desk's comments page ends its hold without touching the count.
    let second = latest_comment().await.unwrap();
    assert!(held("comments", second.id).await);
    app.post(format!("/desk/comments/{}/removal", second.id))
        .acting_as(&moderator)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();
    assert!(!held("comments", second.id).await);
    assert_eq!(open_holds("comment", second.id).await, 0);
    assert_eq!(Post::find(post.id).await.unwrap().unwrap().comments_count, 1);
}

#[laravel::test]
async fn deleting_a_rule_leaves_what_it_held_for_a_moderator(app: Application) {
    let rule_id = rule("word", "freeeps", "hold").await;
    let ayu = fan().await;
    let post = post_by(&app, &ayu, "freeeps").await;
    let admin = staff("admin").await;

    app.delete(format!("/desk/rules/{rule_id}"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/desk/rules");
    assert!(held("posts", post.id).await);
    assert_eq!(open_holds("post", post.id).await, 1);
    let post_id = post.id;
    let note = db::query!("SELECT note FROM reports WHERE target_id = {post_id} AND held")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert!(note.contains("freeeps"), "the case lost the rule's words");

    // Something written after the rule went is posted as usual.
    let later = post_by(&app, &ayu, "freeeps again").await;
    assert!(!held("posts", later.id).await);
}

#[laravel::test]
async fn staff_read_the_rules_and_admins_change_them(app: Application) {
    let ayu = fan().await;
    let (editor, moderator, admin) = (staff("catalogue").await, staff("moderator").await, staff("admin").await);
    let form = [
        ("kind", "link"),
        ("pattern", "https://www.Example.com/path"),
        ("action", "hold"),
    ];

    // Guests sign in; fans find nothing; staff without content review are refused.
    app.get("/desk/rules").await.assert_redirect_to("/login");
    app.post("/desk/rules").form(form).await.assert_redirect_to("/login");
    app.get("/desk/rules").acting_as(&ayu).await.assert_not_found();
    app.post("/desk/rules")
        .acting_as(&ayu)
        .form(form)
        .await
        .assert_not_found();
    app.get("/desk/rules").acting_as(&editor).await.assert_status(403);

    // Moderators read them but don't change them.
    app.get("/desk/rules")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .component("Desk/Rules/Index")
        .equals("can_manage", false);
    app.post("/desk/rules")
        .acting_as(&moderator)
        .form(form)
        .await
        .assert_status(403);

    // Admins add them, stored the way they're compared, with an audit entry.
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([
            ("kind", "link"),
            ("pattern", "https://www.Example.com/path"),
            ("action", "hold"),
            ("note", "Scam shop"),
        ])
        .await
        .assert_redirect_to("/desk/rules");
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([("kind", "word"), ("pattern", "  Big   BAD "), ("action", "refuse")])
        .await
        .assert_redirect_to("/desk/rules");
    let page = app.get("/desk/rules").acting_as(&admin).await.assert_inertia();
    page.equals("can_manage", true)
        .has_count("rules", 2)
        .equals("rules.0.kind", "word")
        .equals("rules.0.pattern", "big bad")
        .equals("rules.1.pattern", "example.com")
        .equals("rules.1.note", "Scam shop")
        .equals("rules.1.created_by", admin.handle.clone());
    let link_rule = db::query!("SELECT id FROM rules WHERE pattern = 'example.com'")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(audited("rule.created", link_rule).await, 1);

    // The same rule twice, something that isn't a site, an unknown kind or action: refused.
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([("kind", "link"), ("pattern", "example.com"), ("action", "refuse")])
        .await
        .assert_invalid(&["pattern"]);
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([("kind", "link"), ("pattern", "not a site"), ("action", "refuse")])
        .await
        .assert_invalid(&["pattern"]);
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([("kind", "regex"), ("pattern", ".*"), ("action", "ban")])
        .await
        .assert_invalid(&["kind", "action"]);

    // Deleting: fans and moderators can't, an unknown id is a 404, and admins leave an entry.
    let target = format!("/desk/rules/{link_rule}");
    app.delete(&target).await.assert_redirect_to("/login");
    app.delete(&target).acting_as(&ayu).await.assert_not_found();
    app.delete(&target).acting_as(&moderator).await.assert_status(403);
    app.delete("/desk/rules/999999999")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.delete("/desk/rules/nope")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.delete(&target)
        .acting_as(&admin)
        .await
        .assert_redirect_to("/desk/rules");
    assert_eq!(audited("rule.deleted", link_rule).await, 1);
    app.delete(&target).acting_as(&admin).await.assert_not_found();

    // A suspended admin is signed out before The Desk answers.
    let mut suspended = staff("admin").await;
    update!(suspended {
        suspended_until: laravel::now().timestamp() + 72.hours()
    })
    .await
    .unwrap();
    app.post("/desk/rules")
        .acting_as(&suspended)
        .form([("kind", "word"), ("pattern", "sneaky"), ("action", "refuse")])
        .await
        .assert_redirect_to("/login");
    let sneaky = db::query!("SELECT count(*) FROM rules WHERE pattern = 'sneaky'")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap_or(0);
    assert_eq!(sneaky, 0);
}

#[laravel::test]
async fn changing_rules_has_its_own_limit(app: Application) {
    let admin = staff("admin").await;

    // Failed attempts count too.
    for _ in 0..30 {
        app.post("/desk/rules")
            .acting_as(&admin)
            .form([("kind", "word"), ("pattern", ""), ("action", "refuse")])
            .await
            .assert_invalid(&["pattern"]);
    }
    app.post("/desk/rules")
        .acting_as(&admin)
        .form([("kind", "word"), ("pattern", "late"), ("action", "refuse")])
        .await
        .assert_status(429);
}

/// The kinds of rule live in three places: the server's list, the table's check and the page.
#[test]
fn the_kinds_match_everywhere() {
    let page = std::fs::read_to_string("resources/js/pages/Desk/Rules/Index.tsx").unwrap();
    let migration = std::fs::read_to_string("database/migrations/2026_12_11_120000_create_rules.rs").unwrap();
    for kind in rules::KINDS {
        assert!(
            page.contains(&format!("value: '{kind}'")),
            "{kind} is missing from the rules page"
        );
        assert!(
            migration.contains(&format!("'{kind}'")),
            "{kind} is missing from the table's check"
        );
    }
}

/// The kinds of notification `user` has, unread, oldest first.
async fn unread_kinds(user: &User) -> Vec<String> {
    let id = user.id;
    db::query!("SELECT kind FROM notifications WHERE user_id = {id} AND read_at IS NULL ORDER BY id")
        .select_as::<String>()
        .await
        .unwrap()
}

#[laravel::test]
async fn letting_a_hold_up_tells_who_the_write_would_have_told_once(app: Application) {
    rule("word", "freeeps", "hold").await;
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let post = post_by(&app, &ben, "Episode thread").await;
    let thread = {
        app.post(format!("/p/{}/comments", post.id))
            .acting_as(&cho)
            .form([("body", "Great episode")])
            .await
            .assert_redirect();
        latest_comment().await.unwrap()
    };
    let cho_id = cho.id;
    db::query!("UPDATE notifications SET read_at = now()")
        .update()
        .await
        .unwrap();

    // A held comment that mentions Cho, a held reply to Cho, and a held post that mentions Ben.
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&ayu)
        .form([("body", format!("freeeps, right @{}?", cho.handle).as_str())])
        .await
        .assert_session_has("status", rules::HELD_MESSAGE);
    let comment = latest_comment().await.unwrap();
    app.post(format!("/comments/{}/replies", thread.id))
        .acting_as(&ayu)
        .form([("body", "freeeps")])
        .await
        .assert_session_has("status", rules::HELD_MESSAGE);
    let reply = latest_comment().await.unwrap();
    app.post("/posts")
        .acting_as(&ayu)
        .form([("body", format!("freeeps @{}", ben.handle).as_str())])
        .await
        .assert_session_has("status", rules::HELD_MESSAGE);
    let held_post = latest_post().await.unwrap();
    assert!(unread_kinds(&ben).await.is_empty());
    assert!(unread_kinds(&cho).await.is_empty());

    // A moderator lets each up: they're told now (Fable N5).
    let moderator = staff("moderator").await;
    for target in [
        format!("comment/{}", comment.id),
        format!("comment/{}", reply.id),
        format!("post/{}", held_post.id),
    ] {
        app.post(format!("/desk/proofs/{target}/decision"))
            .acting_as(&moderator)
            .form([("outcome", "dismissed"), ("reason", "Fine")])
            .await
            .assert_redirect();
    }
    assert_eq!(unread_kinds(&ben).await, ["comment", "mention"]);
    assert_eq!(unread_kinds(&cho).await, ["mention", "reply"]);

    // Once only: taking one down and putting it back from The Desk says nothing new.
    db::query!("UPDATE notifications SET read_at = now() WHERE user_id = {cho_id}")
        .update()
        .await
        .unwrap();
    app.post(format!("/desk/comments/{}/removal", comment.id))
        .acting_as(&moderator)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();
    app.delete(format!("/desk/comments/{}/removal", comment.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert!(unread_kinds(&cho).await.is_empty());
}
