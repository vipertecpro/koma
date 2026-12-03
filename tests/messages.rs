mod support;

use app::actions::{follows, messages};
use app::models::{AuditLog, User};
use laravel::broadcast;
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

async fn fan() -> User {
    User::factory().create().await.unwrap()
}

async fn follow(follower: &User, followee: &User) {
    follows::follow(follower, followee).await.unwrap();
}

async fn latest_conversation() -> i64 {
    db::query!("SELECT max(id) FROM conversations")
        .scalar::<i64>()
        .await
        .unwrap()
        .expect("a conversation was started")
}

async fn latest_message(conversation: i64) -> i64 {
    db::query!("SELECT max(id) FROM messages WHERE conversation_id = {conversation}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap()
}

async fn status(conversation: i64, user: &User) -> String {
    let id = user.id;
    db::query!("SELECT status FROM conversation_members WHERE conversation_id = {conversation} AND user_id = {id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap_or_default()
}

/// `from` writes to `to` and the conversation's id comes back.
async fn direct(app: &Application, from: &User, to: &User, body: &str) -> i64 {
    app.post("/messages")
        .acting_as(from)
        .form([("to", to.handle.as_str()), ("body", body)])
        .await
        .assert_redirect();
    latest_conversation().await
}

async fn group(app: &Application, creator: &User, name: &str, people: &[&User]) -> i64 {
    let handles: Vec<&str> = people.iter().map(|person| person.handle.as_str()).collect();
    app.post("/messages")
        .acting_as(creator)
        .json(json!({ "name": name, "handles": handles }))
        .await
        .assert_redirect();
    latest_conversation().await
}

async fn say(app: &Application, from: &User, conversation: i64, body: &str) {
    app.post(format!("/messages/{conversation}/messages"))
        .acting_as(from)
        .form([("body", body)])
        .await
        .assert_redirect_to(format!("/messages/{conversation}"));
}

#[laravel::test]
async fn fans_who_follow_you_hear_from_you_directly_and_others_get_a_request(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    let kai = fan().await;
    follow(&aki, &ren).await;

    let with_ren = direct(&app, &ren, &aki, "Did you see episode 12?").await;
    let with_kai = direct(&app, &kai, &aki, "Hi! Loved your post.").await;
    assert_eq!(status(with_ren, &aki).await, "active");
    assert_eq!(status(with_kai, &aki).await, "request");

    app.get("/messages")
        .acting_as(&aki)
        .await
        .assert_inertia()
        .component("Messages/Index")
        .has_count("list.conversations", 1)
        .equals("list.conversations.0.id", with_ren)
        .equals("list.conversations.0.title", ren.name.as_str())
        .equals("list.conversations.0.last.text", "Did you see episode 12?")
        .equals("list.conversations.0.unread", 1)
        .equals("messages_unread.inbox", 1)
        .equals("messages_unread.requests", 1);
    app.get("/messages?folder=requests")
        .acting_as(&aki)
        .await
        .assert_inertia()
        .has_count("list.conversations", 1)
        .equals("list.conversations.0.id", with_kai)
        .equals("list.conversations.0.status", "request");

    // Writing again continues the same conversation rather than starting another.
    direct(&app, &ren, &aki, "Hello?").await;
    assert_eq!(latest_conversation().await, with_kai);
}

#[laravel::test]
async fn a_request_waits_after_three_messages_and_declining_reads_the_same(app: Application) {
    let aki = fan().await;
    let kai = fan().await;
    let conversation = direct(&app, &kai, &aki, "One").await;
    say(&app, &kai, conversation, "Two").await;
    say(&app, &kai, conversation, "Three").await;

    let waiting = "They haven't accepted your request yet.";
    app.post(format!("/messages/{conversation}/messages"))
        .acting_as(&kai)
        .form([("body", "Four")])
        .await
        .assert_invalid_messages(&[("body", waiting)]);
    let before = app
        .get(format!("/messages/{conversation}"))
        .acting_as(&kai)
        .await
        .assert_inertia();
    before.equals(
        "conversation.send_block",
        json!(format!("{waiting} You can write more once they do.")),
    );

    // Reading a request shows nothing as seen: receipts start once it's accepted.
    let last = latest_message(conversation).await;
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": last }))
        .await
        .assert_ok();
    app.get(format!("/messages/{conversation}"))
        .acting_as(&kai)
        .await
        .assert_inertia()
        .has_count("conversation.seen", 0);

    let page_before = app
        .get(format!("/messages/{conversation}"))
        .acting_as(&kai)
        .await
        .assert_inertia()
        .prop("conversation")
        .cloned()
        .unwrap();
    let inbox_before = app
        .get("/messages")
        .acting_as(&kai)
        .await
        .assert_inertia()
        .prop("list")
        .cloned()
        .unwrap();

    app.delete(format!("/messages/{conversation}/acceptance"))
        .acting_as(&aki)
        .await
        .assert_redirect_to("/messages?folder=requests");
    assert_eq!(status(conversation, &aki).await, "declined");
    app.get(format!("/messages/{conversation}"))
        .acting_as(&aki)
        .await
        .assert_not_found();

    // Kai can't tell a decline from silence.
    app.post(format!("/messages/{conversation}/messages"))
        .acting_as(&kai)
        .form([("body", "Four")])
        .await
        .assert_invalid_messages(&[("body", waiting)]);
    let page_after = app
        .get(format!("/messages/{conversation}"))
        .acting_as(&kai)
        .await
        .assert_inertia();
    page_after
        .equals(
            "conversation.send_block",
            json!(format!("{waiting} You can write more once they do.")),
        )
        .equals("conversation.title", json!(aki.name))
        .equals("conversation.members_count", 2)
        .has_count("conversation.members", 2);
    assert_eq!(page_after.prop("conversation"), Some(&page_before));
    let inbox_after = app
        .get("/messages")
        .acting_as(&kai)
        .await
        .assert_inertia()
        .prop("list")
        .cloned()
        .unwrap();
    assert_eq!(inbox_after, inbox_before);
    assert_eq!(inbox_after["conversations"][0]["title"], json!(aki.name));
}

#[laravel::test]
async fn accepting_or_replying_to_a_request_opens_the_conversation(app: Application) {
    let aki = fan().await;
    let kai = fan().await;
    let mio = fan().await;
    let first = direct(&app, &kai, &aki, "Hi").await;
    app.post(format!("/messages/{first}/acceptance"))
        .acting_as(&aki)
        .await
        .assert_redirect_to(format!("/messages/{first}"));
    assert_eq!(status(first, &aki).await, "active");

    let second = direct(&app, &mio, &aki, "Hey").await;
    say(&app, &aki, second, "Hey yourself").await;
    assert_eq!(status(second, &aki).await, "active");
    app.get(format!("/messages/{second}"))
        .acting_as(&mio)
        .await
        .assert_inertia()
        .equals("conversation.send_block", json!(null))
        .has_count("conversation.messages", 3)
        .equals("conversation.messages.1.kind", "event")
        .equals(
            "conversation.messages.1.event.description",
            json!(format!("{} accepted the request", aki.name)),
        )
        .equals("conversation.messages.2.text", "Hey yourself")
        .equals("conversation.messages.2.by_me", false);
}

#[laravel::test]
async fn only_members_reach_a_conversation_through_any_door(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    let outsider = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Just us").await;
    let token = app::actions::tokens::issue(&outsider, "test phone").await.unwrap();

    for id in [conversation, 999_999] {
        let base = format!("/messages/{id}");
        let member = format!("{base}/members/{}", aki.handle);
        app.get(&base).acting_as(&outsider).await.assert_not_found();
        app.get(format!("{base}/settings"))
            .acting_as(&outsider)
            .await
            .assert_not_found();
        app.post(format!("{base}/messages"))
            .acting_as(&outsider)
            .form([("body", "let me in")])
            .await
            .assert_not_found();
        app.post(format!("{base}/read"))
            .acting_as(&outsider)
            .json(json!({ "message_id": 1 }))
            .await
            .assert_not_found();
        app.post(format!("{base}/typing"))
            .acting_as(&outsider)
            .await
            .assert_not_found();
        app.post(format!("{base}/acceptance"))
            .acting_as(&outsider)
            .await
            .assert_not_found();
        app.delete(format!("{base}/acceptance"))
            .acting_as(&outsider)
            .await
            .assert_not_found();
        app.put(format!("{base}/settings"))
            .acting_as(&outsider)
            .form([("disappearing", "day")])
            .await
            .assert_not_found();
        app.post(format!("{base}/members"))
            .acting_as(&outsider)
            .json(json!({ "handles": [outsider.handle] }))
            .await
            .assert_not_found();
        app.put(&member)
            .acting_as(&outsider)
            .form([("role", "admin")])
            .await
            .assert_not_found();
        app.delete(&member).acting_as(&outsider).await.assert_not_found();

        let api = format!("/api/v1/conversations/{id}");
        app.get(&api).token(&token).await.assert_not_found();
        app.put(&api)
            .token(&token)
            .json(json!({ "disappearing": "day" }))
            .await
            .assert_not_found();
        app.post(format!("{api}/messages"))
            .token(&token)
            .json(json!({ "body": "let me in" }))
            .await
            .assert_not_found();
        app.post(format!("{api}/read"))
            .token(&token)
            .json(json!({ "message_id": 1 }))
            .await
            .assert_not_found();
        app.post(format!("{api}/typing")).token(&token).await.assert_not_found();
        app.post(format!("{api}/acceptance"))
            .token(&token)
            .await
            .assert_not_found();
        app.delete(format!("{api}/acceptance"))
            .token(&token)
            .await
            .assert_not_found();
        app.post(format!("{api}/members"))
            .token(&token)
            .json(json!({ "handles": [outsider.handle] }))
            .await
            .assert_not_found();
        app.put(format!("{api}/members/{}", aki.handle))
            .token(&token)
            .json(json!({ "role": "admin" }))
            .await
            .assert_not_found();
        app.delete(format!("{api}/members/{}", aki.handle))
            .token(&token)
            .await
            .assert_not_found();
    }

    // Guests are sent to sign in; the app without a token is refused.
    app.get(format!("/messages/{conversation}"))
        .await
        .assert_redirect_to("/login");
    app.get("/api/v1/conversations").await.assert_unauthorized();
    assert_eq!(
        messages::list(&outsider, false, None)
            .await
            .unwrap()
            .conversations
            .len(),
        0
    );
}

#[laravel::test]
async fn people_who_leave_or_are_removed_lose_the_conversation_and_its_signals(app: Application) {
    let admin = fan().await;
    let ren = fan().await;
    let mio = fan().await;
    let kai = fan().await;
    for person in [&ren, &mio, &kai] {
        follow(person, &admin).await;
    }
    let conversation = group(&app, &admin, "Rewatch club", &[&ren, &mio, &kai]).await;
    assert_eq!(status(conversation, &ren).await, "active");

    app.delete(format!("/messages/{conversation}/members/{}", ren.handle))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.delete(format!("/messages/{conversation}/members/{}", mio.handle))
        .acting_as(&mio)
        .await
        .assert_redirect_to("/messages");
    assert_eq!(status(conversation, &ren).await, "removed");
    assert_eq!(status(conversation, &mio).await, "left");
    app.get(format!("/messages/{conversation}"))
        .acting_as(&ren)
        .await
        .assert_not_found();
    app.get(format!("/messages/{conversation}"))
        .acting_as(&mio)
        .await
        .assert_not_found();

    let broadcasts = broadcast::fake();
    say(&app, &admin, conversation, "Friday at eight?").await;
    let sent = broadcasts.broadcast_named("message.sent");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].channels, [format!("private-users.{}", kai.id)]);
    let message_id = latest_message(conversation).await;
    assert_eq!(
        sent[0].payload,
        json!({ "conversation_id": conversation, "message_id": message_id })
    );

    app.post(format!("/messages/{conversation}/typing"))
        .acting_as(&kai)
        .await
        .assert_no_content();
    let typing = broadcasts.broadcast_named("conversation.typing");
    assert_eq!(typing[0].channels, [format!("private-users.{}", admin.id)]);
    assert_eq!(
        typing[0].payload,
        json!({ "conversation_id": conversation, "user_id": kai.id })
    );
}

#[laravel::test]
async fn admins_run_a_group_and_members_cannot(app: Application) {
    let admin = fan().await;
    let ren = fan().await;
    let mio = fan().await;
    let stranger = fan().await;
    follow(&ren, &admin).await;
    let conversation = group(&app, &admin, "Watch party", &[&ren, &mio]).await;
    // Mio doesn't follow the admin, so the group arrives as a request.
    assert_eq!(status(conversation, &mio).await, "request");

    let settings = format!("/messages/{conversation}/settings");
    app.put(&settings)
        .acting_as(&ren)
        .form([("name", "Ren's party")])
        .await
        .assert_forbidden();
    app.post(format!("/messages/{conversation}/members"))
        .acting_as(&ren)
        .json(json!({ "handles": [stranger.handle] }))
        .await
        .assert_forbidden();
    app.delete(format!("/messages/{conversation}/members/{}", mio.handle))
        .acting_as(&ren)
        .await
        .assert_forbidden();
    app.put(format!("/messages/{conversation}/members/{}", ren.handle))
        .acting_as(&ren)
        .form([("role", "admin")])
        .await
        .assert_forbidden();

    app.put(&settings)
        .acting_as(&admin)
        .form([("name", "  Friday   watch party ")])
        .await
        .assert_redirect();
    app.post(format!("/messages/{conversation}/members"))
        .acting_as(&admin)
        .json(json!({ "handles": [format!("@{}", stranger.handle)] }))
        .await
        .assert_redirect();
    assert_eq!(status(conversation, &stranger).await, "request");

    let page = app.get(&settings).acting_as(&ren).await.assert_inertia();
    page.component("Messages/Settings")
        .equals("conversation.name", "Friday watch party")
        .equals("conversation.members_count", 4);
    app.get(format!("/messages/{conversation}"))
        .acting_as(&ren)
        .await
        .assert_inertia()
        .equals("conversation.title", "Friday watch party")
        .equals(
            "conversation.messages.1.event.description",
            format!("{} renamed the group", admin.name),
        );

    // A group always keeps an admin: the only one can't step down, and leaving hands it on.
    app.put(format!("/messages/{conversation}/members/{}", admin.handle))
        .acting_as(&admin)
        .form([("role", "member")])
        .await
        .assert_invalid(&["role"]);
    app.delete(format!("/messages/{conversation}/members/{}", admin.handle))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/messages");
    let promoted = messages::member(conversation, ren.id).await.unwrap().unwrap();
    assert!(promoted.is_admin());
}

#[laravel::test]
async fn a_group_holds_thirty_two_people(app: Application) {
    let admin = fan().await;
    let mut people = Vec::new();
    for _ in 0..31 {
        let person = fan().await;
        follow(&person, &admin).await;
        people.push(person);
    }
    let everyone: Vec<&User> = people.iter().collect();
    let conversation = group(&app, &admin, "Full house", &everyone).await;
    let one_more = fan().await;

    app.post(format!("/messages/{conversation}/members"))
        .acting_as(&admin)
        .json(json!({ "handles": [one_more.handle] }))
        .await
        .assert_invalid_messages(&[("handles", "up to 32 people")]);

    let too_many: Vec<String> = people
        .iter()
        .map(|person| person.handle.clone())
        .chain([one_more.handle.clone()])
        .collect();
    app.post("/messages")
        .acting_as(&admin)
        .json(json!({ "name": "Too many", "handles": too_many }))
        .await
        .assert_invalid(&["handles"]);
}

#[laravel::test]
async fn read_receipts_are_mutual_and_can_be_turned_off(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "First").await;
    let first = latest_message(conversation).await;

    let broadcasts = broadcast::fake();
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": first }))
        .await
        .assert_ok()
        .assert_json_path("unread", 0);
    assert_eq!(
        broadcasts.broadcast_named("conversation.seen")[0].channels,
        [format!("private-users.{}", ren.id)]
    );
    app.get(format!("/messages/{conversation}"))
        .acting_as(&ren)
        .await
        .assert_inertia()
        .has_count("conversation.seen", 1)
        .equals("conversation.seen.0.user_id", aki.id)
        .equals("conversation.seen.0.message_id", first);

    // Aki turns receipts off: what they read next stays unseen, and they no longer see Ren's.
    app.put("/messages/receipts")
        .acting_as(&aki)
        .json(json!({ "on": false }))
        .await
        .assert_redirect();
    say(&app, &ren, conversation, "Second").await;
    let second = latest_message(conversation).await;
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": second }))
        .await
        .assert_ok();
    // Turning receipts off hides where you've read to, including what was shown before.
    app.get(format!("/messages/{conversation}"))
        .acting_as(&ren)
        .await
        .assert_inertia()
        .has_count("conversation.seen", 0);
    say(&app, &aki, conversation, "Reply").await;
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&ren)
        .json(json!({ "message_id": latest_message(conversation).await }))
        .await
        .assert_ok();
    app.get(format!("/messages/{conversation}"))
        .acting_as(&aki)
        .await
        .assert_inertia()
        .has_count("conversation.seen", 0);
}

#[laravel::test]
async fn reading_clears_the_unread_badge(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "One").await;
    say(&app, &ren, conversation, "Two").await;
    assert_eq!(messages::unread(aki.id).await.unwrap().inbox, 2);

    // A read position past the end is held to the last message, so the count can't go wrong.
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": i64::MAX }))
        .await
        .assert_ok();
    assert_eq!(messages::unread(aki.id).await.unwrap().inbox, 0);
}

#[laravel::test]
async fn disappearing_messages_hide_when_due_and_the_sweep_deletes_them(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Before the timer").await;
    app.put(format!("/messages/{conversation}/settings"))
        .acting_as(&aki)
        .form([("disappearing", "day")])
        .await
        .assert_redirect();
    say(&app, &ren, conversation, "Gone tomorrow").await;
    let fleeting = latest_message(conversation).await;

    let lasts = db::query!(
        "SELECT expires_at > now() + interval '23 hours' AND expires_at < now() + interval '25 hours' \
         FROM messages WHERE id = {fleeting}"
    )
    .scalar::<bool>()
    .await
    .unwrap();
    assert_eq!(lasts, Some(true));
    assert_eq!(messages::unread(aki.id).await.unwrap().inbox, 2);

    db::query!("UPDATE messages SET expires_at = now() - interval '1 second' WHERE id = {fleeting}")
        .update()
        .await
        .unwrap();
    let page = app
        .get(format!("/messages/{conversation}"))
        .acting_as(&aki)
        .await
        .assert_inertia();
    page.equals("conversation.disappear_after", 86_400);
    let texts: Vec<String> = (0..3)
        .filter_map(|i| {
            page.prop(&format!("conversation.messages.{i}.text"))
                .and_then(|text| text.as_str())
                .map(str::to_owned)
        })
        .collect();
    assert!(!texts.iter().any(|text| text == "Gone tomorrow"));

    assert_eq!(messages::sweep().await.unwrap(), 1);
    let left = db::query!("SELECT count(*) FROM messages WHERE id = {fleeting}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(left, Some(0));
    assert_eq!(messages::unread(aki.id).await.unwrap().inbox, 1);
    assert_eq!(messages::sweep().await.unwrap(), 0);
}

#[laravel::test]
async fn bodies_and_group_names_are_encrypted_at_rest(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&ren, &aki).await;
    let conversation = group(&app, &aki, "Secret santa", &[&ren]).await;
    say(&app, &aki, conversation, "I drew Ren!").await;

    let stored = db::query!("SELECT body FROM messages WHERE conversation_id = {conversation} AND kind = 'text'")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert!(!stored.contains("Ren"));
    assert_eq!(laravel::crypt::decrypt_string(&stored).unwrap(), "I drew Ren!");
    let name = db::query!("SELECT name FROM conversations WHERE id = {conversation}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert!(!name.contains("santa"));
}

#[laravel::test]
async fn people_who_cannot_be_messaged_all_get_the_same_answer(app: Application) {
    let aki = fan().await;
    let mut banned = fan().await;
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    let mut suspended = fan().await;
    update!(suspended {
        suspended_until: laravel::now() + std::time::Duration::from_secs(3600)
    })
    .await
    .unwrap();
    let new = User::factory().not_onboarded().create().await.unwrap();

    for to in [
        "nobody_here_at_all".to_owned(),
        banned.handle.clone(),
        suspended.handle.clone(),
        new.handle.clone(),
        aki.handle.clone(),
        "bad handle, with commas".to_owned(),
    ] {
        app.post("/messages")
            .acting_as(&aki)
            .form([("to", to.as_str()), ("body", "Hello")])
            .await
            .assert_invalid_messages(&[("to", "You can't message that person.")]);
    }
    let count = db::query!("SELECT count(*) FROM conversations")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(count, Some(0));
}

#[laravel::test]
async fn message_requests_are_limited(_app: Application) {
    let sender = fan().await;
    for _ in 0..10 {
        let person = fan().await;
        messages::start_direct(&sender, &person.handle, "Hi!", None)
            .await
            .unwrap();
    }
    let one_more = fan().await;
    let refused = messages::start_direct(&sender, &one_more.handle, "Hi!", None).await;
    assert!(refused.is_err());

    // People who follow you aren't requests, so they don't count.
    let friend = fan().await;
    follow(&friend, &sender).await;
    messages::start_direct(&sender, &friend.handle, "Hi!", None)
        .await
        .unwrap();
}

#[laravel::test]
async fn typing_is_throttled(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Hi").await;
    for _ in 0..30 {
        app.post(format!("/messages/{conversation}/typing"))
            .acting_as(&ren)
            .await
            .assert_no_content();
    }
    app.post(format!("/messages/{conversation}/typing"))
        .acting_as(&ren)
        .await
        .assert_too_many_requests();
}

#[laravel::test]
async fn the_app_starts_reads_and_answers_conversations_with_its_token(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let token = app::actions::tokens::issue(&ren, "test phone").await.unwrap();
    let aki_token = app::actions::tokens::issue(&aki, "test phone").await.unwrap();

    let started = app
        .post("/api/v1/conversations")
        .token(&token)
        .json(json!({ "to": aki.handle, "body": "From my phone" }))
        .await
        .assert_ok()
        .json();
    let id = started["id"].as_i64().unwrap();
    assert_eq!(started["messages"][0]["text"], "From my phone");

    app.post(format!("/api/v1/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "body": "Still here" }))
        .await
        .assert_ok();
    app.get("/api/v1/conversations")
        .token(&aki_token)
        .await
        .assert_ok()
        .assert_json_path("conversations.0.id", id)
        .assert_json_path("conversations.0.unread", 2)
        .assert_json_path("unread.inbox", 2);
    let last = latest_message(id).await;
    app.post(format!("/api/v1/conversations/{id}/read"))
        .token(&aki_token)
        .json(json!({ "message_id": last }))
        .await
        .assert_ok()
        .assert_json_path("unread", 0);
    app.post(format!("/api/v1/conversations/{id}/typing"))
        .token(&aki_token)
        .await
        .assert_no_content();
    app.put("/api/v1/me/read-receipts")
        .token(&aki_token)
        .json(json!({ "on": false }))
        .await
        .assert_ok()
        .assert_json_path("read_receipts", false);
    app.get("/api/v1/contacts")
        .token(&aki_token)
        .await
        .assert_ok()
        .assert_json_path("contacts.0.handle", ren.handle.as_str());
}

/// The recipient reports a message the way the report sheet does.
async fn report(app: &Application, reporter: &User, message: i64) {
    let id = message.to_string();
    app.post("/reports")
        .acting_as(reporter)
        .form([
            ("target_type", "message"),
            ("target_id", id.as_str()),
            ("reason", "harassment"),
        ])
        .await
        .assert_redirect();
}

#[laravel::test]
async fn the_desk_shows_who_talked_and_never_what(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Something private").await;
    let message = latest_message(conversation).await;
    let moderator = fan().await;
    support::grant(&moderator, "moderator").await;
    let helper = fan().await;
    support::grant(&helper, "support").await;

    app.get("/desk/conversations").acting_as(&aki).await.assert_not_found();
    app.get("/desk/conversations")
        .acting_as(&helper)
        .await
        .assert_forbidden();
    app.get(format!("/desk/conversations/{conversation}"))
        .acting_as(&helper)
        .await
        .assert_forbidden();

    let list = app
        .get(format!("/desk/conversations?person=@{}", aki.handle))
        .acting_as(&moderator)
        .await
        .assert_inertia();
    list.component("Desk/Conversations/Index")
        .has_count("conversations", 1)
        .equals("conversations.0.messages_count", 1)
        .equals("conversations.0.reported", 0);
    let searched = AuditLog::query()
        .filter(AuditLog::action.eq("conversations.searched"))
        .first()
        .await
        .unwrap()
        .expect("narrowing the list to one person is audited");
    assert_eq!(searched.subject_id, Some(aki.id));
    assert_eq!(searched.actor_id, Some(moderator.id));
    let shown = app
        .get(format!("/desk/conversations/{conversation}"))
        .acting_as(&moderator)
        .await
        .assert_inertia();
    shown
        .component("Desk/Conversations/Show")
        .has_count("detail.members", 2)
        .has_count("detail.reported", 0)
        .equals("can_read_reported", true);
    assert!(!shown.prop("detail").unwrap().to_string().contains("Something private"));
    let viewed = AuditLog::query()
        .filter(AuditLog::action.eq("conversation.viewed"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(viewed.subject_id, Some(conversation));

    // Nothing reported: the text stays private even from staff.
    let reveal = format!("/desk/conversations/{conversation}/reported/{message}");
    app.post(&reveal).acting_as(&moderator).await.assert_not_found();

    report(&app, &aki, message).await;
    app.get(format!("/desk/conversations/{conversation}"))
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .has_count("detail.reported", 1)
        .equals("detail.reported.0.reports_count", 1);
    app.post(&reveal).acting_as(&helper).await.assert_forbidden();
    app.post(&reveal)
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_json_path("body", "Something private");
    let read = AuditLog::query()
        .filter(AuditLog::action.eq("message.read_reported"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.actor_id, Some(moderator.id));
    assert_eq!(read.subject_id, Some(message));

    // A reported message is only readable through its own conversation.
    let other = direct(&app, &aki, &moderator, "Unrelated").await;
    app.post(format!("/desk/conversations/{other}/reported/{message}"))
        .acting_as(&moderator)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_client_without_a_live_connection_catches_up_by_cursor(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let token = app::actions::tokens::issue(&aki, "test phone").await.unwrap();
    let conversation = direct(&app, &ren, &aki, "First").await;

    let pulse = app
        .get("/api/v1/conversations/pulse")
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(pulse["unread"]["inbox"], 1);
    let version = pulse["version"].as_str().unwrap().to_owned();
    app.get("/api/v1/conversations/pulse")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("version", version.as_str());

    let had = latest_message(conversation).await;
    say(&app, &ren, conversation, "Second").await;
    say(&app, &ren, conversation, "Third").await;
    let pulse = app
        .get("/api/v1/conversations/pulse")
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_ne!(pulse["version"], version.as_str());
    assert_eq!(pulse["unread"]["inbox"], 3);

    let newer = app
        .get(format!("/api/v1/conversations/{conversation}?after={had}"))
        .token(&token)
        .await
        .assert_ok()
        .json();
    let texts: Vec<&str> = newer["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["text"].as_str())
        .collect();
    assert_eq!(texts, ["Second", "Third"]);
    assert_eq!(newer["more"], false);

    // Too much missed for one answer: the client is told to load the newest page instead.
    let ren_id = ren.id;
    db::query!(
        "INSERT INTO messages (conversation_id, user_id, kind, body) \
         SELECT {conversation}, {ren_id}, 'text', 'not a real cipher' FROM generate_series(1, 101)"
    )
    .insert()
    .await
    .unwrap();
    let flood = app
        .get(format!("/api/v1/conversations/{conversation}?after={had}"))
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(flood["messages"].as_array().unwrap().len(), 100);
    assert_eq!(flood["more"], true);

    // A cursor opens nothing for someone outside the conversation.
    let kai = fan().await;
    let kai_token = app::actions::tokens::issue(&kai, "test phone").await.unwrap();
    app.get(format!("/api/v1/conversations/{conversation}?after={had}"))
        .token(&kai_token)
        .await
        .assert_not_found();

    // The website's badge asks the same question.
    app.get("/messages/pulse")
        .acting_as(&aki)
        .await
        .assert_ok()
        .assert_json_path("unread.inbox", 3);
}

#[laravel::test]
async fn guests_and_suspended_fans_reach_no_messages(app: Application) {
    let mut aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Hi").await;
    let token = app::actions::tokens::issue(&aki, "test phone").await.unwrap();

    for path in [
        "/messages".to_owned(),
        "/messages/new".to_owned(),
        "/messages/pulse".to_owned(),
        format!("/messages/{conversation}"),
        format!("/messages/{conversation}/settings"),
    ] {
        app.get(&path).await.assert_redirect_to("/login");
    }
    app.post(format!("/messages/{conversation}/messages"))
        .form([("body", "Hello")])
        .await
        .assert_redirect_to("/login");
    for path in [
        "/api/v1/conversations".to_owned(),
        "/api/v1/conversations/pulse".to_owned(),
        format!("/api/v1/conversations/{conversation}"),
    ] {
        app.get(&path).await.assert_status(401);
    }

    // Suspended while signed in: the session and the phone's token both stop answering.
    update!(aki {
        suspended_until: laravel::now() + std::time::Duration::from_secs(3600)
    })
    .await
    .unwrap();
    app.get(format!("/messages/{conversation}"))
        .acting_as(&aki)
        .await
        .assert_redirect_to("/login");
    app.get(format!("/api/v1/conversations/{conversation}"))
        .token(&token)
        .await
        .assert_status(401);
}

async fn unread_of(conversation: i64, user: &User) -> i64 {
    let id = user.id;
    db::query!(
        "SELECT unread_count::bigint FROM conversation_members WHERE conversation_id = {conversation} AND user_id = {id}"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap()
}

async fn activity_of(conversation: i64, user: &User) -> i64 {
    let id = user.id;
    db::query!("SELECT activity_id FROM conversation_members WHERE conversation_id = {conversation} AND user_id = {id}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn a_group_invitation_stays_one_invitation_until_accepted(app: Application) {
    let aki = fan().await;
    let kai = fan().await;
    let conversation = group(&app, &kai, "Late night", &[&aki]).await;
    assert_eq!(status(conversation, &aki).await, "request");
    let placed = activity_of(conversation, &aki).await;

    let broadcasts = broadcast::fake();
    for body in ["One", "Two", "Three", "Four", "Five"] {
        say(&app, &kai, conversation, body).await;
    }

    // However much the group says, Aki has one invitation: one unread, the same place in Aki's
    // requests, the invitation as its preview, and no live signals.
    assert_eq!(unread_of(conversation, &aki).await, 1);
    assert_eq!(activity_of(conversation, &aki).await, placed);
    app.get("/messages?folder=requests")
        .acting_as(&aki)
        .await
        .assert_inertia()
        .equals(
            "list.conversations.0.last.text",
            json!(format!("{} started the group", kai.name)),
        )
        // The description names who did it, so no author is put in front.
        .equals("list.conversations.0.last.author", json!(null));
    let hers = format!("private-users.{}", aki.id);
    assert!(
        broadcasts
            .broadcast_named("message.sent")
            .iter()
            .all(|sent| !sent.channels.contains(&hers))
    );
    messages::sweep().await.unwrap();
    assert_eq!(unread_of(conversation, &aki).await, 1);

    app.post(format!("/messages/{conversation}/acceptance"))
        .acting_as(&aki)
        .await
        .assert_redirect_to(format!("/messages/{conversation}"));
    say(&app, &kai, conversation, "Welcome").await;
    assert_eq!(unread_of(conversation, &aki).await, 2);
}

#[laravel::test]
async fn the_request_cap_holds_through_timers_and_retries(app: Application) {
    let aki = fan().await;
    let kai = fan().await;
    let conversation = direct(&app, &kai, &aki, "One").await;

    // No timer until Aki accepts: it would post events she never agreed to see.
    app.put(format!("/messages/{conversation}/settings"))
        .acting_as(&kai)
        .form([("disappearing", "day")])
        .await
        .assert_invalid_messages(&[("disappearing", "You can set a timer once they accept your request.")]);

    say(&app, &kai, conversation, "Two").await;
    say(&app, &kai, conversation, "Three").await;
    // Even if the messages disappear, the three still count.
    db::query!("UPDATE messages SET expires_at = now() - interval '1 second' WHERE conversation_id = {conversation}")
        .update()
        .await
        .unwrap();
    messages::sweep().await.unwrap();
    app.post(format!("/messages/{conversation}/messages"))
        .acting_as(&kai)
        .form([("body", "Four")])
        .await
        .assert_invalid_messages(&[(
            "body",
            "They haven't accepted your request yet. You can write more once they do.",
        )]);

    // The app retries a send whose answer it lost: the message is stored once.
    let token = app::actions::tokens::issue(&kai, "test phone").await.unwrap();
    app.post(format!("/messages/{conversation}/acceptance"))
        .acting_as(&aki)
        .await
        .assert_redirect();
    let first = app
        .post(format!("/api/v1/conversations/{conversation}/messages"))
        .token(&token)
        .json(json!({ "body": "Only once", "client_id": "phone-1" }))
        .await
        .assert_ok()
        .json();
    let again = app
        .post(format!("/api/v1/conversations/{conversation}/messages"))
        .token(&token)
        .json(json!({ "body": "Only once", "client_id": "phone-1" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(first["id"], again["id"]);
    let stored =
        db::query!("SELECT count(*) FROM messages WHERE conversation_id = {conversation} AND client_id = 'phone-1'")
            .scalar::<i64>()
            .await
            .unwrap();
    assert_eq!(stored, Some(1));
}

#[laravel::test]
async fn a_banned_authors_messages_leave_previews_and_counts(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    follow(&ren, &aki).await;
    let conversation = direct(&app, &aki, &ren, "Hello").await;
    let mine = latest_message(conversation).await;
    say(&app, &ren, conversation, "Buy followers here").await;
    assert_eq!(unread_of(conversation, &aki).await, 1);

    let ren_id = ren.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {ren_id}")
        .update()
        .await
        .unwrap();

    app.get("/messages")
        .acting_as(&aki)
        .await
        .assert_inertia()
        .equals("list.conversations.0.last.text", "Hello");
    // The page's newest message is Aki's own; reading up to it clears what she can't see.
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": mine }))
        .await
        .assert_ok();
    assert_eq!(unread_of(conversation, &aki).await, 0);
}

async fn block(app: &Application, me: &User, them: &User) {
    app.post(format!("/@{}/block", them.handle))
        .acting_as(me)
        .await
        .assert_redirect();
}

/// The fan's notifications, as the app reads them.
async fn notices(app: &Application, user: &User) -> serde_json::Value {
    app.get("/api/v1/notifications")
        .token(app::actions::tokens::issue(user, "phone").await.unwrap())
        .await
        .assert_ok()
        .json()
}

async fn notices_unread(user: &User) -> i64 {
    app::actions::notifications::unread(user.id).await.unwrap()
}

#[laravel::test]
async fn a_block_closes_a_direct_conversation_both_ways(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    follow(&aki, &ren).await;
    follow(&ren, &aki).await;
    let conversation = direct(&app, &ren, &aki, "Hi").await;
    let aki_token = app::actions::tokens::issue(&aki, "phone").await.unwrap();
    let ren_token = app::actions::tokens::issue(&ren, "phone").await.unwrap();
    app.get("/api/v1/contacts")
        .token(&aki_token)
        .await
        .assert_json_path("contacts.0.handle", ren.handle.as_str());

    block(&app, &aki, &ren).await;
    let broadcasts = broadcast::fake();

    // Both are shown it closed, with no reason, so neither is offered a composer (Fable N8).
    app.get(format!("/messages/{conversation}"))
        .acting_as(&ren)
        .await
        .assert_inertia()
        .equals("conversation.closed", true)
        .equals("conversation.send_block", serde_json::Value::Null);
    app.get(format!("/api/v1/conversations/{conversation}"))
        .token(&aki_token)
        .await
        .assert_json_path("closed", true);

    // Neither can write in it, start another, or find the other among their contacts.
    for (from, to, token) in [(&ren, &aki, &ren_token), (&aki, &ren, &aki_token)] {
        app.post(format!("/messages/{conversation}/messages"))
            .acting_as(from)
            .form([("body", "Still there?")])
            .await
            .assert_not_found();
        app.post(format!("/api/v1/conversations/{conversation}/messages"))
            .token(token)
            .json(json!({ "body": "Still there?" }))
            .await
            .assert_not_found();
        app.post("/messages")
            .acting_as(from)
            .form([("to", to.handle.as_str()), ("body", "Hello")])
            .await
            .assert_invalid_messages(&[("to", "You can't message that person.")]);
        app.get("/api/v1/contacts")
            .token(token)
            .await
            .assert_json_count_at("contacts", 0);
    }
    // Typing reaches nobody, and nothing was sent.
    app.post(format!("/messages/{conversation}/typing"))
        .acting_as(&ren)
        .await
        .assert_no_content();
    assert!(broadcasts.broadcast_named("conversation.typing").is_empty());
    assert!(broadcasts.broadcast_named("message.sent").is_empty());
    let count = db::query!("SELECT count(*) FROM messages WHERE conversation_id = {conversation}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(count, Some(1));
}

#[laravel::test]
async fn a_request_from_someone_blocked_is_hidden_and_cannot_be_accepted(app: Application) {
    let aki = fan().await;
    let kai = fan().await;
    let conversation = direct(&app, &kai, &aki, "Hi! Loved your post.").await;
    assert_eq!(status(conversation, &aki).await, "request");
    assert_eq!(messages::unread(aki.id).await.unwrap().requests, 1);

    block(&app, &aki, &kai).await;

    app.get("/messages?folder=requests")
        .acting_as(&aki)
        .await
        .assert_inertia()
        .has_count("list.conversations", 0)
        .equals("messages_unread.requests", 0);
    let token = app::actions::tokens::issue(&aki, "phone").await.unwrap();
    let list: serde_json::Value = app
        .get("/api/v1/conversations?folder=requests")
        .token(&token)
        .await
        .assert_json_count_at("conversations", 0)
        .json();
    // The pulse the app's badge and the website's fallback read agrees with the list (Fable N1).
    let pulse: serde_json::Value = app
        .get("/api/v1/conversations/pulse")
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(pulse["unread"], list["unread"]);
    assert_eq!(pulse["unread"]["requests"], 0);
    app.get("/messages/pulse")
        .acting_as(&aki)
        .await
        .assert_ok()
        .assert_json_path("unread.requests", 0);
    app.post(format!("/messages/{conversation}/acceptance"))
        .acting_as(&aki)
        .await
        .assert_not_found();
    app.post(format!("/api/v1/conversations/{conversation}/acceptance"))
        .token(&token)
        .await
        .assert_not_found();
    assert_eq!(status(conversation, &aki).await, "request");
}

#[laravel::test]
async fn in_a_group_a_block_stops_signals_and_notifications_between_the_two(app: Application) {
    let admin = fan().await;
    let aki = fan().await;
    let ren = fan().await;
    for person in [&aki, &ren] {
        follow(person, &admin).await;
    }
    let conversation = group(&app, &admin, "Rewatch club", &[&aki, &ren]).await;
    block(&app, &aki, &ren).await;
    let broadcasts = broadcast::fake();

    // A group stays open to both; only what passes between them stops.
    say(&app, &ren, conversation, "Friday at eight?").await;
    let sent = broadcasts.broadcast_named("message.sent");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].channels, [format!("private-users.{}", admin.id)]);
    app.post(format!("/messages/{conversation}/typing"))
        .acting_as(&aki)
        .await
        .assert_no_content();
    let typing = broadcasts.broadcast_named("conversation.typing");
    assert_eq!(typing[0].channels, [format!("private-users.{}", admin.id)]);

    let (aki_id, ren_id) = (aki.id, ren.id);
    let told =
        db::query!("SELECT count(*) FROM notifications WHERE kind = 'message' AND user_id IN ({aki_id}, {ren_id})")
            .scalar::<i64>()
            .await
            .unwrap();
    assert_eq!(told, Some(0));
    assert_eq!(
        notices(&app, &admin).await["notifications"][0]["summary"],
        format!("{} wrote in a group chat", ren.name)
    );
}

#[laravel::test]
async fn messages_and_group_invitations_notify_once_per_conversation(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    let kai = fan().await;
    follow(&aki, &ren).await;

    let conversation = direct(&app, &ren, &aki, "One").await;
    say(&app, &ren, conversation, "Two").await;
    let request = direct(&app, &kai, &aki, "Hi! Loved your post.").await;
    let list = notices(&app, &aki).await;
    assert_eq!(list["notifications"].as_array().unwrap().len(), 2);
    assert_eq!(list["notifications"][0]["kind"], "message");
    assert_eq!(
        list["notifications"][0]["summary"],
        format!("{} wants to message you", kai.name)
    );
    assert_eq!(list["notifications"][0]["url"], format!("/messages/{request}"));
    assert_eq!(
        list["notifications"][0]["conversation"],
        json!({ "id": request, "group": false, "request": true })
    );
    assert_eq!(
        list["notifications"][1]["summary"],
        format!("{} sent you a message", ren.name)
    );
    assert_eq!(list["notifications"][1]["others"], 0);
    // Nobody's words leave the conversation, and the sender hears nothing of their own.
    assert_eq!(list["notifications"][1]["excerpt"], json!(null));
    assert!(!list.to_string().contains("One") && !list.to_string().contains("Two"));
    let ren_id = ren.id;
    let own = db::query!("SELECT count(*) FROM notifications WHERE user_id = {ren_id} AND kind = 'message'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(own, Some(0));

    // Reading the conversation reads its notification too.
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": i64::MAX }))
        .await
        .assert_ok();
    assert_eq!(notices_unread(&aki).await, 1);

    // A group: a follower is added, anyone else invited; a fan who muted messages hears nothing.
    let admin = fan().await;
    let mio = fan().await;
    follow(&aki, &admin).await;
    app.put("/settings/notifications")
        .acting_as(&mio)
        .json(json!({ "kind": "message", "enabled": false }))
        .await
        .assert_ok();
    let club = group(&app, &admin, "Rewatch club", &[&aki, &mio]).await;
    assert_eq!(
        notices(&app, &aki).await["notifications"][0]["summary"],
        format!("{} added you to a group chat", admin.name)
    );
    let mios = notices(&app, &mio).await;
    assert_eq!(mios["notifications"][0]["kind"], "group_added");
    assert_eq!(
        mios["notifications"][0]["summary"],
        format!("{} invited you to a group chat", admin.name)
    );
    app.post(format!("/messages/{club}/members"))
        .acting_as(&admin)
        .json(json!({ "handles": [ren.handle] }))
        .await
        .assert_redirect();
    assert_eq!(notices(&app, &ren).await["notifications"][0]["kind"], "group_added");

    say(&app, &admin, club, "Friday at eight?").await;
    assert_eq!(
        notices(&app, &aki).await["notifications"][0]["summary"],
        format!("{} wrote in a group chat", admin.name)
    );
    let mio_id = mio.id;
    let muted = db::query!("SELECT count(*) FROM notifications WHERE user_id = {mio_id} AND kind = 'message'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(muted, Some(0));

    // Removed from the group, its notifications go with it.
    app.delete(format!("/messages/{club}/members/{}", aki.handle))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let after = notices(&app, &aki).await;
    assert!(
        after["notifications"]
            .as_array()
            .unwrap()
            .iter()
            .all(|notice| notice["conversation"]["id"] != club)
    );
}

#[laravel::test]
async fn a_member_reports_a_message_and_staff_decide_it(app: Application) {
    let aki = fan().await;
    let ren = fan().await;
    let kai = fan().await;
    follow(&aki, &ren).await;
    let conversation = direct(&app, &ren, &aki, "Before the timer").await;
    app.put(format!("/messages/{conversation}/settings"))
        .acting_as(&aki)
        .form([("disappearing", "day")])
        .await
        .assert_redirect();
    say(&app, &ren, conversation, "Something nasty").await;
    let message = latest_message(conversation).await;
    let id = message.to_string();
    let form = [
        ("target_type", "message"),
        ("target_id", id.as_str()),
        ("reason", "harassment"),
    ];

    // A guest, its author, and someone outside the conversation can't report it.
    app.post("/reports").form(form).await.assert_redirect_to("/login");
    app.post("/reports")
        .acting_as(&ren)
        .form(form)
        .await
        .assert_invalid(&["target_id"]);
    app.post("/reports").acting_as(&kai).form(form).await.assert_not_found();
    app.post("/api/v1/reports")
        .token(app::actions::tokens::issue(&kai, "phone").await.unwrap())
        .json(json!({ "target_type": "message", "target_id": message, "reason": "harassment" }))
        .await
        .assert_not_found();

    report(&app, &aki, message).await;
    report(&app, &aki, message).await;
    #[derive(db::FromRow)]
    struct Row {
        target_user_id: i64,
        excerpt: Option<String>,
    }
    let rows = db::query!("SELECT target_user_id, excerpt FROM reports WHERE target_type = 'message'")
        .select_as::<Row>()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1, "a second report from the same fan is the same report");
    assert_eq!(rows[0].target_user_id, ren.id);
    assert_eq!(rows[0].excerpt, None, "a message's text is never copied into a report");

    // Its time runs out while the report waits: the sweep keeps it for staff.
    db::query!("UPDATE messages SET expires_at = now() - interval '1 second' WHERE id = {message}")
        .update()
        .await
        .unwrap();
    assert_eq!(messages::sweep().await.unwrap(), 0);
    let kept = db::query!("SELECT count(*) FROM messages WHERE id = {message}")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(kept, Some(1));
    let moderator = fan().await;
    support::grant(&moderator, "moderator").await;
    let reveal = format!("/desk/conversations/{conversation}/reported/{message}");
    app.post(&reveal)
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_json_path("body", "Something nasty");

    let case = format!("/desk/proofs/message/{message}");
    app.get(&case).acting_as(&aki).await.assert_not_found();
    app.get(&case)
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("case.target_type", "message")
        .equals("case.person.handle", ren.handle.as_str())
        .equals("case.content", json!(null))
        .equals("case.link", format!("/desk/conversations/{conversation}"))
        .equals("case.gone", false)
        .has_count("case.reports", 1);
    app.get("/desk/proofs")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("queue.0.target_type", "message")
        .equals("queue.0.link", format!("/desk/conversations/{conversation}"));
    app.post(format!("{case}/decision"))
        .acting_as(&moderator)
        .form([("outcome", "removed"), ("reason", "Harassment")])
        .await
        .assert_invalid(&["outcome"]);
    app.post(format!("{case}/decision"))
        .acting_as(&moderator)
        .form([("outcome", "warned"), ("reason", "Harassment")])
        .await
        .assert_redirect();

    // Decided: private again, and gone at the next sweep.
    app.post(&reveal).acting_as(&moderator).await.assert_not_found();
    assert_eq!(messages::sweep().await.unwrap(), 1);
    let token = app::actions::tokens::issue(&aki, "phone").await.unwrap();
    app.get("/api/v1/me/reports")
        .token(&token)
        .await
        .assert_json_path("data.0.target_type", "message")
        .assert_json_path("data.0.about", ren.handle.as_str())
        .assert_json_path("data.0.outcome", "action");
}

/// The texts `user` reads in a conversation, through the app's API.
async fn texts(app: &Application, user: &User, conversation: i64) -> Vec<String> {
    let token = app::actions::tokens::issue(user, "phone").await.unwrap();
    let view: serde_json::Value = app
        .get(format!("/api/v1/conversations/{conversation}"))
        .token(token)
        .await
        .assert_ok()
        .json();
    view["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["kind"] == "text")
        .map(|message| message["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[laravel::test]
async fn in_a_group_a_block_hides_each_ones_messages_and_receipts_from_the_other(app: Application) {
    let admin = fan().await;
    let aki = fan().await;
    let ren = fan().await;
    for person in [&aki, &ren] {
        follow(person, &admin).await;
    }
    let conversation = group(&app, &admin, "Rewatch club", &[&aki, &ren]).await;
    say(&app, &admin, conversation, "Welcome").await;
    let welcome = latest_message(conversation).await;
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": welcome }))
        .await
        .assert_ok();
    say(&app, &ren, conversation, "Before the block").await;
    assert_eq!(unread_of(conversation, &aki).await, 1);

    // Blocking takes Ren's text out of Aki's count at once (Fable N3), and Ren no longer sees how
    // far Aki has read (N2).
    block(&app, &aki, &ren).await;
    assert_eq!(unread_of(conversation, &aki).await, 0);
    let ren_token = app::actions::tokens::issue(&ren, "phone").await.unwrap();
    let view: serde_json::Value = app
        .get(format!("/api/v1/conversations/{conversation}"))
        .token(&ren_token)
        .await
        .assert_ok()
        .json();
    let seen: Vec<i64> = view["seen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|seen| seen["user_id"].as_i64().unwrap())
        .collect();
    assert_eq!(seen, [admin.id]);
    assert_eq!(texts(&app, &aki, conversation).await, ["Welcome"]);

    // What Ren writes now: the page, the inbox preview, the count, the pulse and the signals agree.
    let broadcasts = broadcast::fake();
    say(&app, &ren, conversation, "Friday at eight?").await;
    assert_eq!(
        broadcasts.broadcast_named("message.sent")[0].channels,
        [format!("private-users.{}", admin.id)]
    );
    assert_eq!(unread_of(conversation, &aki).await, 0);
    assert_eq!(unread_of(conversation, &admin).await, 2);
    assert_eq!(texts(&app, &aki, conversation).await, ["Welcome"]);
    let aki_token = app::actions::tokens::issue(&aki, "phone").await.unwrap();
    app.get("/api/v1/conversations")
        .token(&aki_token)
        .await
        .assert_json_path("conversations.0.last.text", "Welcome")
        .assert_json_path("conversations.0.unread", 0);
    app.get("/api/v1/conversations/pulse")
        .token(&aki_token)
        .await
        .assert_json_path("unread.inbox", 0);
    // Reading recounts by the same rule.
    app.post(format!("/messages/{conversation}/read"))
        .acting_as(&aki)
        .json(json!({ "message_id": welcome }))
        .await
        .assert_ok()
        .assert_json_path("unread", 0);

    // Unblocking brings Ren's text back, unread.
    app.delete(format!("/@{}/block", ren.handle))
        .acting_as(&aki)
        .await
        .assert_redirect();
    assert_eq!(unread_of(conversation, &aki).await, 2);
    assert_eq!(
        texts(&app, &aki, conversation).await,
        ["Welcome", "Before the block", "Friday at eight?"]
    );

    // It works both ways, and the group's own changes still reach both.
    block(&app, &aki, &ren).await;
    say(&app, &aki, conversation, "Hello all").await;
    assert_eq!(unread_of(conversation, &ren).await, 0);
    assert!(!texts(&app, &ren, conversation).await.contains(&"Hello all".to_owned()));
    let broadcasts = broadcast::fake();
    app.delete(format!("/api/v1/conversations/{conversation}/members/{}", ren.handle))
        .token(&ren_token)
        .await
        .assert_no_content();
    let updated = broadcasts.broadcast_named("conversation.updated");
    assert!(
        updated[0].channels.contains(&format!("private-users.{}", aki.id)),
        "Aki's member list doesn't go stale"
    );
}

#[laravel::test]
async fn only_what_a_member_can_read_can_be_reported(app: Application) {
    let admin = fan().await;
    let aki = fan().await;
    let mio = fan().await;
    follow(&aki, &admin).await;
    // Mio doesn't follow the admin, so Mio is invited and sees only the invitation.
    let conversation = group(&app, &admin, "Rewatch club", &[&aki, &mio]).await;
    assert_eq!(status(conversation, &mio).await, "request");
    say(&app, &admin, conversation, "Spoilers ahead").await;
    let message = latest_message(conversation).await;
    let id = message.to_string();
    let form = [
        ("target_type", "message"),
        ("target_id", id.as_str()),
        ("reason", "harassment"),
    ];
    app.post("/reports").acting_as(&mio).form(form).await.assert_not_found();

    // Nor can someone a block hides it from (Fable N3).
    block(&app, &aki, &admin).await;
    app.post("/reports").acting_as(&aki).form(form).await.assert_not_found();
    let reports = db::query!("SELECT count(*) FROM reports WHERE target_type = 'message'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(reports, Some(0));
}
