mod support;

use app::actions::{blocks, reports, tokens};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn fan() -> User {
    User::factory().create().await.unwrap()
}

async fn post_by(author: &User, body: &str) -> Post {
    create!(Post {
        user_id: author.id,
        body: body,
    })
    .await
    .unwrap()
}

async fn open_reports(target_type: &str, target_id: i64) -> i64 {
    db::query!(
        "SELECT count(*) FROM reports WHERE target_type = {target_type} AND target_id = {target_id} AND status = 'open'"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap_or(0)
}

fn report(kind: &str, id: i64, reason: &str) -> Vec<(String, String)> {
    vec![
        ("target_type".into(), kind.into()),
        ("target_id".into(), id.to_string()),
        ("reason".into(), reason.into()),
    ]
}

#[laravel::test]
async fn a_fan_reports_a_post_once_and_hears_it_was_received(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Episode 12: the twist is that the captain dies").await;

    app.post("/reports")
        .acting_as(&ben)
        .form(report("post", post.id, "spoiler"))
        .await
        .assert_redirect()
        .assert_session_has("status", reports::Filed::New.message());

    // The report keeps whose it is and what the reporter saw, so an edit or a delete afterwards
    // doesn't change what staff judge.
    let post_id = post.id;
    #[derive(db::FromRow)]
    struct Row {
        target_user_id: i64,
        excerpt: Option<String>,
        reporter_id: Option<i64>,
    }
    let row = db::query!(
        "SELECT target_user_id, excerpt, reporter_id FROM reports WHERE target_type = 'post' AND target_id = {post_id}"
    )
    .select_one_as::<Row>()
    .await
    .unwrap()
    .unwrap();
    assert_eq!(row.target_user_id, ayu.id);
    assert_eq!(row.reporter_id, Some(ben.id));
    assert_eq!(
        row.excerpt.as_deref(),
        Some("Episode 12: the twist is that the captain dies")
    );

    // A second tap says so instead of stacking the queue.
    app.post("/reports")
        .acting_as(&ben)
        .form(report("post", post.id, "spam"))
        .await
        .assert_redirect()
        .assert_session_has("status", reports::Filed::Already.message());
    assert_eq!(open_reports("post", post.id).await, 1);
}

#[laravel::test]
async fn the_app_reports_through_the_api_with_the_same_rules(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Free episodes at a pirate site").await;
    let comment = create!(Comment {
        post_id: post.id,
        user_id: ayu.id,
        body: "Link in my bio",
    })
    .await
    .unwrap();
    let token = tokens::issue(&ben, "phone").await.unwrap();

    app.get("/api/v1/reports/reasons")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", reports::REASONS.len())
        .assert_json_path("data.0.key", "spoiler")
        .assert_json_path("note_limit", 500);

    app.post("/api/v1/reports")
        .token(&token)
        .json(json!({ "target_type": "comment", "target_id": comment.id, "reason": "copyright" }))
        .await
        .assert_status(201)
        .assert_json_path("already", false);
    app.post("/api/v1/reports")
        .token(&token)
        .json(json!({ "target_type": "comment", "target_id": comment.id, "reason": "copyright" }))
        .await
        .assert_ok()
        .assert_json_path("already", true);
    app.post("/api/v1/reports")
        .token(&token)
        .json(json!({ "target_type": "user", "target_id": ayu.id, "reason": "spam", "note": "Posts the same link everywhere" }))
        .await
        .assert_status(201);

    // Their own reports, newest first, with whose and why but nothing about staff.
    app.get("/api/v1/me/reports")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.target_type", "user")
        .assert_json_path("data.0.about", ayu.handle.as_str())
        .assert_json_path("data.0.status", "open")
        .assert_json_path("data.1.reason", "copyright")
        .assert_json_path("next", serde_json::Value::Null);

    // Nobody else's reports show up in anyone's list.
    let cho = tokens::issue(&fan().await, "phone").await.unwrap();
    app.get("/api/v1/me/reports")
        .token(&cho)
        .await
        .assert_json_count_at("data", 0);
}

#[laravel::test]
async fn reports_page_by_cursor(app: Application) {
    let ben = fan().await;
    for _ in 0..(reports::MINE_PAGE + 2) {
        let author = fan().await;
        let post = post_by(&author, "Something").await;
        app.post("/reports")
            .acting_as(&ben)
            .form(report("post", post.id, "spam"))
            .await
            .assert_redirect();
        app.travel(7.seconds());
    }
    let token = tokens::issue(&ben, "phone").await.unwrap();

    let first = app.get("/api/v1/me/reports").token(&token).await;
    first.assert_json_count_at("data", reports::MINE_PAGE as usize);
    let next = first.json()["next"].as_i64().expect("a cursor");
    app.get(format!("/api/v1/me/reports?before={next}"))
        .token(&token)
        .await
        .assert_json_count_at("data", 2)
        .assert_json_path("next", serde_json::Value::Null);

    // A cursor whose row is gone still works: it's only a position.
    db::query!("DELETE FROM reports WHERE id = {next}")
        .delete()
        .await
        .unwrap();
    app.get(format!("/api/v1/me/reports?before={next}"))
        .token(&token)
        .await
        .assert_json_count_at("data", 2);
}

#[laravel::test]
async fn nobody_reports_their_own_things(app: Application) {
    let ayu = fan().await;
    let post = post_by(&ayu, "Mine").await;
    let comment = create!(Comment {
        post_id: post.id,
        user_id: ayu.id,
        body: "Also mine",
    })
    .await
    .unwrap();

    for (kind, id) in [("post", post.id), ("comment", comment.id), ("user", ayu.id)] {
        app.post("/reports")
            .acting_as(&ayu)
            .form(report(kind, id, "spam"))
            .await
            .assert_invalid(&["target_id"]);
    }
    assert_eq!(open_reports("post", post.id).await, 0);
}

#[laravel::test]
async fn what_a_fan_cant_see_they_cant_report(app: Application) {
    let (ayu, ben, cho, dev) = (fan().await, fan().await, fan().await, fan().await);
    let token = tokens::issue(&ben, "phone").await.unwrap();

    // Nothing at that id.
    app.post("/reports")
        .acting_as(&ben)
        .form(report("post", 999_999, "spam"))
        .await
        .assert_not_found();

    // A post staff removed.
    let removed = post_by(&ayu, "Gone").await;
    let removed_id = removed.id;
    db::query!("UPDATE posts SET removed_at = now() WHERE id = {removed_id}")
        .update()
        .await
        .unwrap();
    app.post("/reports")
        .acting_as(&ben)
        .form(report("post", removed.id, "spam"))
        .await
        .assert_not_found();

    // A banned fan's post and profile.
    let mut banned = fan().await;
    let theirs = post_by(&banned, "Banned").await;
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    for (kind, id) in [("post", theirs.id), ("user", banned.id)] {
        app.post("/reports")
            .acting_as(&ben)
            .form(report(kind, id, "spam"))
            .await
            .assert_not_found();
    }

    // Behind a block, either way: Cho blocked Ben, and Ben blocked Dev.
    blocks::block(&cho, &ben).await.unwrap();
    blocks::block(&ben, &dev).await.unwrap();
    let chos = post_by(&cho, "Cho's").await;
    let devs = post_by(&dev, "Dev's").await;
    let chos_comment = create!(Comment {
        post_id: devs.id,
        user_id: cho.id,
        body: "Cho's comment",
    })
    .await
    .unwrap();
    // Failed attempts count against the limit too, which slows anyone probing for hidden posts.
    app.travel(61.seconds());
    for (kind, id) in [
        ("post", chos.id),
        ("post", devs.id),
        ("comment", chos_comment.id),
        ("user", cho.id),
    ] {
        app.post("/reports")
            .acting_as(&ben)
            .form(report(kind, id, "harassment"))
            .await
            .assert_not_found();
        app.post("/api/v1/reports")
            .token(&token)
            .json(json!({ "target_type": kind, "target_id": id, "reason": "harassment" }))
            .await
            .assert_not_found();
    }

    // Blocking and reporting go together: Ben can still report Dev, whom he blocked.
    app.travel(61.seconds());
    app.post("/reports")
        .acting_as(&ben)
        .form(report("user", dev.id, "harassment"))
        .await
        .assert_redirect();
    assert_eq!(open_reports("user", dev.id).await, 1);
    assert_eq!(open_reports("user", cho.id).await, 0);
}

#[laravel::test]
async fn reports_need_a_signed_in_fan_in_good_standing(app: Application) {
    let ayu = fan().await;
    let post = post_by(&ayu, "Hello").await;

    app.post("/reports")
        .form(report("post", post.id, "spam"))
        .await
        .assert_redirect_to("/login");
    app.post("/api/v1/reports")
        .json(json!({ "target_type": "post", "target_id": post.id, "reason": "spam" }))
        .await
        .assert_status(401);
    app.get("/api/v1/me/reports").await.assert_status(401);

    // A suspended fan is signed out on the website and their token answers nothing.
    let mut suspended = fan().await;
    let token = tokens::issue(&suspended, "phone").await.unwrap();
    update!(suspended {
        suspended_until: laravel::now().timestamp() + 72.hours()
    })
    .await
    .unwrap();
    app.post("/reports")
        .acting_as(&suspended)
        .form(report("post", post.id, "spam"))
        .await
        .assert_redirect_to("/login");
    app.post("/api/v1/reports")
        .token(&token)
        .json(json!({ "target_type": "post", "target_id": post.id, "reason": "spam" }))
        .await
        .assert_status(401);
    assert_eq!(open_reports("post", post.id).await, 0);
}

#[laravel::test]
async fn a_report_is_one_of_the_listed_reasons_with_a_bounded_note(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Hello").await;
    let token = tokens::issue(&ben, "phone").await.unwrap();
    let send = |body: serde_json::Value| app.post("/api/v1/reports").token(&token).json(body);

    send(json!({ "target_type": "post", "target_id": post.id, "reason": "boring" }))
        .await
        .assert_invalid(&["reason"]);
    send(json!({ "target_type": "listing", "target_id": post.id, "reason": "spam" }))
        .await
        .assert_invalid(&["target_type"]);
    send(json!({ "target_type": "post", "target_id": "first", "reason": "spam" }))
        .await
        .assert_invalid(&["target_id"]);
    // "Something else" needs a note, and a note has a limit, counted in characters: 500 kanji fit.
    send(json!({ "target_type": "post", "target_id": post.id, "reason": "other", "note": "   " }))
        .await
        .assert_invalid(&["note"]);
    send(json!({ "target_type": "post", "target_id": post.id, "reason": "other", "note": "x".repeat(501) }))
        .await
        .assert_invalid(&["note"]);
    send(json!({ "target_type": "post", "target_id": post.id, "reason": "other", "note": "漫".repeat(500) }))
        .await
        .assert_status(201);
}

#[laravel::test]
async fn reporting_has_its_own_limit(app: Application) {
    let ben = fan().await;
    let mut posts = Vec::new();
    for _ in 0..11 {
        posts.push(post_by(&fan().await, "Something").await);
    }
    for post in &posts[..10] {
        app.post("/reports")
            .acting_as(&ben)
            .form(report("post", post.id, "spam"))
            .await
            .assert_redirect();
    }
    let response = app
        .post("/reports")
        .acting_as(&ben)
        .form(report("post", posts[10].id, "spam"))
        .await;
    response.assert_status(429);
    assert!(response.header("retry-after").is_some());
}

#[laravel::test]
async fn settings_safety_lists_your_reports_only(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let post = post_by(&ayu, "Hello").await;
    app.post("/reports")
        .acting_as(&ben)
        .form(report("post", post.id, "spam"))
        .await
        .assert_redirect();

    app.get("/settings/safety")
        .acting_as(&ben)
        .await
        .assert_inertia()
        .has_count("reports", 1)
        .equals("reports.0.about", ayu.handle.as_str())
        .equals("reports.0.status", "open");
    app.get("/settings/safety")
        .acting_as(&cho)
        .await
        .assert_inertia()
        .has_count("reports", 0);
}

#[laravel::test]
async fn the_proof_desk_groups_reports_for_moderators_only(app: Application) {
    let (ayu, ben, cho, dev) = (fan().await, fan().await, fan().await, fan().await);
    let post = post_by(&ayu, "A threat").await;
    let other = post_by(&ayu, "Spam").await;
    for (fan, post_id, reason) in [
        (&ben, post.id, "violence"),
        (&cho, post.id, "harassment"),
        (&dev, post.id, "violence"),
        (&ben, other.id, "spam"),
        (&cho, other.id, "spam"),
        (&dev, other.id, "spam"),
    ] {
        app.post("/reports")
            .acting_as(fan)
            .form(report("post", post_id, reason))
            .await
            .assert_redirect();
    }

    // Fans, and staff whose role doesn't include moderating content, don't find it.
    app.get("/desk/proofs").acting_as(&ben).await.assert_not_found();
    let editor = fan().await;
    support::grant(&editor, "catalogue").await;
    app.get("/desk/proofs").acting_as(&editor).await.assert_status(403);
    app.get("/desk/proofs").await.assert_redirect_to("/login");

    let moderator = fan().await;
    support::grant(&moderator, "moderator").await;
    let page = app.get("/desk/proofs").acting_as(&moderator).await;
    page.assert_inertia()
        .has_count("queue", 2)
        .equals("waiting", 2)
        // Urgent first, even though the other has as many reports.
        .equals("queue.0.target_id", post.id)
        .equals("queue.0.urgent", true)
        .equals("queue.0.reports", 3)
        .equals("queue.0.reasons", json!(["violence", "harassment"]))
        .equals("queue.0.link", format!("/p/{}", post.id))
        .equals("queue.1.target_id", other.id);
    // Nothing on the page says who reported.
    let body = page.text();
    for reporter in [&ben, &cho, &dev] {
        assert!(!body.contains(&reporter.handle), "the queue names a reporter");
    }

    // A post its author deleted stays in the queue with what was reported.
    Post::find(other.id).await.unwrap().unwrap().delete().await.unwrap();
    app.get("/desk/proofs")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("queue.1.gone", true)
        .equals("queue.1.excerpt", "Spam")
        .equals("queue.1.link", serde_json::Value::Null);
}

/// The reasons live in three places: the server's list, the shared report sheet and the table's
/// check constraint. This keeps them in step.
#[test]
fn the_reasons_match_everywhere() {
    let sheet = std::fs::read_to_string("packages/ui/src/components/Report.tsx").unwrap();
    let migration = std::fs::read_to_string("database/migrations/2026_12_11_100000_create_reports.rs").unwrap();
    for (key, label) in reports::REASONS {
        assert!(sheet.contains(&format!("key: '{key}'")), "{key} isn't in the sheet");
        assert!(
            sheet.contains(&format!("label: '{label}'")),
            "{label} isn't in the sheet"
        );
        assert!(
            migration.contains(&format!("'{key}'")),
            "{key} isn't in the check constraint"
        );
    }
    assert_eq!(sheet.matches("key: '").count(), reports::REASONS.len());
}
