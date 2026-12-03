mod support;

use app::actions::{decisions, tokens};
use app::models::{Comment, Post, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn fan() -> User {
    User::factory().create().await.unwrap()
}

async fn staff(role: &str) -> User {
    let user = fan().await;
    support::grant(&user, role).await;
    user
}

async fn post_by(author: &User, body: &str) -> Post {
    create!(Post {
        user_id: author.id,
        body: body,
    })
    .await
    .unwrap()
}

async fn reported(app: &Application, reporter: &User, kind: &str, id: i64, reason: &str) {
    app.post("/reports")
        .acting_as(reporter)
        .form(vec![
            ("target_type".to_owned(), kind.to_owned()),
            ("target_id".to_owned(), id.to_string()),
            ("reason".to_owned(), reason.to_owned()),
        ])
        .await
        .assert_redirect();
}

fn decision(outcome: &str, reason: &str, days: Option<i64>) -> Vec<(String, String)> {
    let mut form = vec![
        ("outcome".to_owned(), outcome.to_owned()),
        ("reason".to_owned(), reason.to_owned()),
    ];
    if let Some(days) = days {
        form.push(("days".to_owned(), days.to_string()));
    }
    form
}

async fn count(what: &str, target_type: &str, target_id: i64) -> i64 {
    let query = match what {
        "open" => db::query!(
            "SELECT count(*) FROM reports WHERE status = 'open' AND target_type = {target_type} AND target_id = {target_id}"
        ),
        "decisions" => {
            db::query!("SELECT count(*) FROM decisions WHERE target_type = {target_type} AND target_id = {target_id}")
        }
        _ => db::query!(
            "SELECT count(*) FROM audit_logs WHERE action = 'report.decided' \
             AND subject_type = {target_type} AND subject_id = {target_id}"
        ),
    };
    query.scalar::<i64>().await.unwrap().unwrap_or(0)
}

#[laravel::test]
async fn only_staff_who_review_content_open_a_case(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Pirated stream link").await;
    reported(&app, &ben, "post", post.id, "copyright").await;
    let case = format!("/desk/proofs/post/{}", post.id);
    let decide = format!("{case}/decision");

    app.get(&case).await.assert_redirect_to("/login");
    app.post(&decide)
        .form(decision("removed", "Piracy", None))
        .await
        .assert_redirect_to("/login");
    app.get(&case).acting_as(&ben).await.assert_not_found();
    app.post(&decide)
        .acting_as(&ben)
        .form(decision("removed", "Piracy", None))
        .await
        .assert_not_found();
    let editor = staff("catalogue").await;
    app.get(&case).acting_as(&editor).await.assert_status(403);
    app.post(&decide)
        .acting_as(&editor)
        .form(decision("dismissed", "Fine", None))
        .await
        .assert_status(403);

    let moderator = staff("moderator").await;
    // Blocks are between fans; they don't hide anything from staff at work.
    blocks_each_other(&ayu, &moderator).await;
    let page = app.get(&case).acting_as(&moderator).await;
    page.assert_inertia()
        .equals("case.target_type", "post")
        .equals("case.person.handle", ayu.handle.clone())
        .equals("case.content", "Pirated stream link")
        .has_count("case.reports", 1)
        .equals("case.reports.0.reason", "copyright")
        .equals("case.decidable", true);
    assert!(!page.text().contains(&ben.handle), "the case names a reporter");

    // Something nobody reported, a type that isn't one, and an id that isn't a number are 404s.
    let quiet = post_by(&ayu, "Nobody minds this").await;
    app.get(format!("/desk/proofs/post/{}", quiet.id))
        .acting_as(&moderator)
        .await
        .assert_not_found();
    app.post(format!("/desk/proofs/post/{}/decision", quiet.id))
        .acting_as(&moderator)
        .form(decision("dismissed", "Fine", None))
        .await
        .assert_not_found();
    app.get(format!("/desk/proofs/comment/{}", post.id))
        .acting_as(&moderator)
        .await
        .assert_not_found();
    app.get(format!("/desk/proofs/series/{}", post.id))
        .acting_as(&moderator)
        .await
        .assert_not_found();
    app.get("/desk/proofs/post/abc")
        .acting_as(&moderator)
        .await
        .assert_not_found();

    // A suspended moderator is signed out before The Desk answers.
    let mut suspended = staff("moderator").await;
    update!(suspended {
        suspended_until: laravel::now().timestamp() + 72.hours()
    })
    .await
    .unwrap();
    app.get(&case).acting_as(&suspended).await.assert_redirect_to("/login");
}

async fn blocks_each_other(a: &User, b: &User) {
    let (a, b) = (a.id, b.id);
    db::query!("INSERT INTO blocks (blocker_id, blocked_id) VALUES ({a}, {b}), ({b}, {a})")
        .statement()
        .await
        .unwrap();
}

#[laravel::test]
async fn removing_a_reported_post_answers_everyone_without_naming_staff(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    let post = post_by(&ayu, "The captain dies in episode 12").await;
    reported(&app, &ben, "post", post.id, "spoiler").await;
    reported(&app, &cho, "post", post.id, "spoiler").await;
    let moderator = staff("moderator").await;

    app.post(format!("/desk/proofs/post/{}/decision", post.id))
        .acting_as(&moderator)
        .form(decision(
            "removed",
            "Spoils episode 12 without the spoiler switch",
            None,
        ))
        .await
        .assert_redirect_to("/desk/proofs")
        .assert_session_has("status", "Decided. Nothing else waits for you.");

    let post = Post::find(post.id).await.unwrap().unwrap();
    assert!(post.removed_at.is_some());
    assert_eq!(post.removed_by, Some(moderator.id));
    assert_eq!(count("open", "post", post.id).await, 0);
    assert_eq!(count("decisions", "post", post.id).await, 1);
    // The audit entry was written with the decision.
    assert_eq!(count("audit", "post", post.id).await, 1);
    let post_id = post.id;
    let closed = db::query!(
        "SELECT count(*) FROM reports r JOIN decisions d ON d.id = r.decision_id \
         WHERE r.target_type = 'post' AND r.target_id = {post_id} AND r.status = 'closed' AND d.decided_by IS NOT NULL"
    )
    .scalar::<i64>()
    .await
    .unwrap();
    assert_eq!(closed, Some(2));

    // Each reporter hears it was removed, and nothing says who removed it.
    let token = tokens::issue(&ben, "phone").await.unwrap();
    let heard = app.get("/api/v1/me/reports").token(&token).await;
    heard
        .assert_ok()
        .assert_json_path("data.0.outcome", "removed")
        .assert_json_path("data.0.status", "closed");
    assert!(!heard.text().contains(&moderator.handle));

    // The author sees what and why, and nothing says who.
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    let theirs = app.get("/api/v1/me/decisions").token(&token).await;
    theirs
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.outcome", "removed")
        .assert_json_path("data.0.reason", "Spoils episode 12 without the spoiler switch")
        .assert_json_path("data.0.link", format!("/p/{}", post.id))
        .assert_json_path("data.0.reversed", false);
    assert!(!theirs.text().contains(&moderator.handle));
    assert!(!theirs.text().contains("decided_by"));
    app.get("/settings/safety")
        .acting_as(&ayu)
        .await
        .assert_inertia()
        .has_count("decisions", 1)
        .equals("decisions.0.outcome", "removed");
}

#[laravel::test]
async fn dismissing_and_warning(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let fine = post_by(&ayu, "Hot take: the dub is better").await;
    let rude = post_by(&ayu, "Everyone who likes the dub is an idiot").await;
    reported(&app, &ben, "post", fine.id, "harassment").await;
    reported(&app, &ben, "post", rude.id, "harassment").await;
    let moderator = staff("moderator").await;

    // Deciding one moves straight on to the next.
    app.post(format!("/desk/proofs/post/{}/decision", fine.id))
        .acting_as(&moderator)
        .form(decision("dismissed", "An opinion, not harassment", None))
        .await
        .assert_redirect_to(format!("/desk/proofs/post/{}", rude.id))
        .assert_session_has("status", "Decided. Here's the next one.");
    app.post(format!("/desk/proofs/post/{}/decision", rude.id))
        .acting_as(&moderator)
        .form(decision("warned", "Calling people idiots isn't on", None))
        .await
        .assert_redirect_to("/desk/proofs");

    // Both stay up.
    assert!(Post::find(fine.id).await.unwrap().unwrap().removed_at.is_none());
    assert!(Post::find(rude.id).await.unwrap().unwrap().removed_at.is_none());

    // The reporter hears "no rule broken" and "action taken", in that order back from newest.
    let token = tokens::issue(&ben, "phone").await.unwrap();
    app.get("/api/v1/me/reports")
        .token(&token)
        .await
        .assert_json_path("data.0.outcome", "action")
        .assert_json_path("data.1.outcome", "no_action");

    // The author hears about the warning, and never about the dismissed report.
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    app.get("/api/v1/me/decisions")
        .token(&token)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.outcome", "warned")
        .assert_json_path("data.0.reason", "Calling people idiots isn't on");
}

#[laravel::test]
async fn suspending_and_banning_sign_the_fan_out(app: Application) {
    let (ayu, ben, cho) = (fan().await, fan().await, fan().await);
    reported(&app, &ben, "user", ayu.id, "impersonation").await;
    let moderator = staff("moderator").await;
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    let case = format!("/desk/proofs/user/{}/decision", ayu.id);

    // A suspension needs its days, within a year, and a profile can't be "removed".
    for (form, field) in [
        (decision("suspended", "Posing as a studio", None), "days"),
        (decision("suspended", "Posing as a studio", Some(0)), "days"),
        (decision("suspended", "Posing as a studio", Some(366)), "days"),
        (decision("removed", "Posing as a studio", None), "outcome"),
        (decision("warned", "   ", None), "reason"),
        (decision("archived", "Posing as a studio", None), "outcome"),
    ] {
        app.post(&case)
            .acting_as(&moderator)
            .form(form)
            .await
            .assert_invalid(&[field]);
    }
    assert_eq!(count("open", "user", ayu.id).await, 1);

    app.post(&case)
        .acting_as(&moderator)
        .form(decision("suspended", "Posing as a studio", Some(3)))
        .await
        .assert_redirect();
    let ayu_now = User::find(ayu.id).await.unwrap().unwrap();
    assert_eq!(ayu_now.standing(), app::models::Standing::Suspended);
    app.get("/api/v1/me").token(&token).await.assert_status(401);
    let ayu_id = ayu.id;
    let days = db::query!("SELECT days FROM decisions WHERE target_type = 'user' AND target_id = {ayu_id}")
        .scalar::<i32>()
        .await
        .unwrap();
    assert_eq!(days, Some(3));

    // Banning over a comment takes the comment down too.
    let post = post_by(&cho, "Who is the best captain?").await;
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&ben)
        .form(vec![("body".to_owned(), "Here's my address, come fight me".to_owned())])
        .await
        .assert_redirect();
    let post_id = post.id;
    let comment_id = db::query!("SELECT id FROM comments WHERE post_id = {post_id}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap();
    let comment = Comment::find(comment_id).await.unwrap().unwrap();
    reported(&app, &cho, "comment", comment.id, "violence").await;
    app.post(format!("/desk/proofs/comment/{}/decision", comment.id))
        .acting_as(&moderator)
        .form(decision("banned", "Threats", None))
        .await
        .assert_redirect();
    let ben_now = User::find(ben.id).await.unwrap().unwrap();
    assert_eq!(ben_now.standing(), app::models::Standing::Banned);
    assert!(Comment::find(comment.id).await.unwrap().unwrap().removed_at.is_some());
}

#[laravel::test]
async fn nobody_decides_about_their_peers_seniors_or_themselves(app: Application) {
    let ben = fan().await;
    let (moderator, peer, admin) = (staff("moderator").await, staff("moderator").await, staff("admin").await);
    let peer_post = post_by(&peer, "A moderator's own post").await;
    let admin_post = post_by(&admin, "An admin's own post").await;
    reported(&app, &ben, "post", peer_post.id, "spam").await;
    reported(&app, &ben, "post", admin_post.id, "spam").await;

    // A peer's and a senior's are listed, marked, and refused.
    app.get("/desk/proofs")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("queue.0.decidable", false)
        .equals("queue.1.decidable", false);
    for post in [&peer_post, &admin_post] {
        app.get(format!("/desk/proofs/post/{}", post.id))
            .acting_as(&moderator)
            .await
            .assert_inertia()
            .equals("case.decidable", false);
        app.post(format!("/desk/proofs/post/{}/decision", post.id))
            .acting_as(&moderator)
            .form(decision("dismissed", "Looks fine", None))
            .await
            .assert_status(403);
    }

    // An admin decides the moderator's, but not their own.
    app.get(format!("/desk/proofs/post/{}", admin_post.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("case.decidable", false)
        .equals("case.why_not", "This is about you, so someone else decides it.");
    app.post(format!("/desk/proofs/post/{}/decision", admin_post.id))
        .acting_as(&admin)
        .form(decision("dismissed", "Mine is fine", None))
        .await
        .assert_status(403);
    app.post(format!("/desk/proofs/post/{}/decision", peer_post.id))
        .acting_as(&admin)
        .form(decision("removed", "Spam, even from staff", None))
        .await
        .assert_redirect();
    assert_eq!(count("open", "post", peer_post.id).await, 0);
    assert_eq!(count("open", "post", admin_post.id).await, 1);
}

#[laravel::test]
async fn the_second_decision_finds_it_already_decided(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Buy followers here").await;
    reported(&app, &ben, "post", post.id, "spam").await;
    let (first, second) = (staff("moderator").await, staff("moderator").await);
    let decide = format!("/desk/proofs/post/{}/decision", post.id);

    app.post(&decide)
        .acting_as(&first)
        .form(decision("removed", "Spam", None))
        .await
        .assert_redirect();
    // The second moderator's form was open on the same case: nothing is applied twice.
    app.post(&decide)
        .acting_as(&second)
        .form(decision("banned", "Spam", None))
        .await
        .assert_redirect_to("/desk/proofs")
        .assert_session_has("status", "Someone else decided this one first.");
    assert_eq!(count("decisions", "post", post.id).await, 1);
    assert_eq!(count("audit", "post", post.id).await, 1);
    assert_eq!(
        User::find(ayu.id).await.unwrap().unwrap().standing(),
        app::models::Standing::Active
    );

    // The case now shows what was decided, and offers nothing more.
    app.get(format!("/desk/proofs/post/{}", post.id))
        .acting_as(&second)
        .await
        .assert_inertia()
        .has_count("case.reports", 0)
        .equals("case.latest.outcome", "removed")
        .equals("case.latest.by", first.handle.clone());
}

#[laravel::test]
async fn the_desk_pages_record_decisions_too(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Leaked episode, link in bio").await;
    reported(&app, &ben, "post", post.id, "copyright").await;
    reported(&app, &ben, "user", ayu.id, "copyright").await;
    let moderator = staff("moderator").await;

    // A removal from The Desk's posts page closes the report and tells everyone, as the Proof
    // desk would; restoring the post marks that decision reversed.
    app.post(format!("/desk/posts/{}/removal", post.id))
        .acting_as(&moderator)
        .form(vec![("reason".to_owned(), "Piracy".to_owned())])
        .await
        .assert_redirect();
    assert_eq!(count("open", "post", post.id).await, 0);
    let token = tokens::issue(&ben, "phone").await.unwrap();
    app.get("/api/v1/me/reports")
        .token(&token)
        .await
        .assert_json_path("data.1.outcome", "removed");
    app.delete(format!("/desk/posts/{}/removal", post.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    let ayu_token = tokens::issue(&ayu, "phone").await.unwrap();
    app.get("/api/v1/me/decisions")
        .token(&ayu_token)
        .await
        .assert_json_path("data.0.outcome", "removed")
        .assert_json_path("data.0.reversed", true);

    // A suspension from the person page closes the report about the profile, with its audit
    // entry in the same transaction; lifting it marks it reversed.
    app.post(format!("/desk/people/{}/suspension", ayu.id))
        .acting_as(&moderator)
        .form(vec![
            ("days".to_owned(), "2".to_owned()),
            ("reason".to_owned(), "Piracy, twice".to_owned()),
        ])
        .await
        .assert_redirect();
    assert_eq!(count("open", "user", ayu.id).await, 0);
    let ayu_id = ayu.id;
    let audited =
        db::query!("SELECT count(*) FROM audit_logs WHERE action = 'person.suspended' AND subject_id = {ayu_id}")
            .scalar::<i64>()
            .await
            .unwrap();
    assert_eq!(audited, Some(1));
    app.delete(format!("/desk/people/{}/suspension", ayu.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    let reversed = db::query!(
        "SELECT count(*) FROM decisions WHERE target_user_id = {ayu_id} AND outcome = 'suspended' AND reversed_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await
    .unwrap();
    assert_eq!(reversed, Some(1));
}

#[laravel::test]
async fn your_decisions_page_by_cursor_and_are_yours_only(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let moderator = staff("moderator").await;
    for n in 0..31 {
        let post = post_by(&ayu, &format!("Post {n}")).await;
        decisions::record(&moderator, "post", post.id, ayu.id, "warned", "Careful", None)
            .await
            .unwrap();
    }

    let token = tokens::issue(&ayu, "phone").await.unwrap();
    let first = app.get("/api/v1/me/decisions").token(&token).await;
    first.assert_ok().assert_json_count_at("data", 30);
    let next = first.json()["next"].as_i64().unwrap();
    app.get(format!("/api/v1/me/decisions?before={next}"))
        .token(&token)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("next", serde_json::Value::Null);

    // Another fan sees none of them, a guest is turned away, and so is a suspended fan.
    let token = tokens::issue(&ben, "phone").await.unwrap();
    app.get("/api/v1/me/decisions")
        .token(&token)
        .await
        .assert_json_count_at("data", 0);
    app.get("/api/v1/me/decisions").await.assert_status(401);
    let mut ayu = ayu;
    let token = tokens::issue(&ayu, "phone").await.unwrap();
    update!(ayu {
        suspended_until: laravel::now().timestamp() + 24.hours()
    })
    .await
    .unwrap();
    app.get("/api/v1/me/decisions").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn deciding_shares_the_moderation_limit(app: Application) {
    let (ayu, ben) = (fan().await, fan().await);
    let post = post_by(&ayu, "Spam").await;
    reported(&app, &ben, "post", post.id, "spam").await;
    let moderator = staff("moderator").await;
    let decide = format!("/desk/proofs/post/{}/decision", post.id);

    // Failed attempts count too.
    for _ in 0..60 {
        app.post(&decide)
            .acting_as(&moderator)
            .form(decision("", "", None))
            .await
            .assert_invalid(&["outcome"]);
    }
    app.post(&decide)
        .acting_as(&moderator)
        .form(decision("removed", "Spam", None))
        .await
        .assert_status(429);
    assert_eq!(count("open", "post", post.id).await, 1);
}

/// The outcomes live in three places: the server's list, the table's check and the case page.
#[test]
fn the_outcomes_match_everywhere() {
    let page = std::fs::read_to_string("resources/js/pages/Desk/Proofs/Show.tsx").unwrap();
    let migration = std::fs::read_to_string("database/migrations/2026_12_11_110000_create_decisions.rs").unwrap();
    for outcome in decisions::OUTCOMES {
        assert!(
            page.contains(&format!("value: '{outcome}'")),
            "{outcome} is missing from the case page"
        );
        assert!(
            migration.contains(&format!("'{outcome}'")),
            "{outcome} is missing from the table's check"
        );
    }
}
