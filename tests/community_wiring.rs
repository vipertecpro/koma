//! Track C's markers for tracks A, B and D, wired at the merge: clubs, pages and events tell the
//! people they concern (with no actor, so nobody behind a club or page is named), blocks reach
//! friends, members, the people going and answering, and an answer's counts go out live.

mod support;

use app::actions::{blocks, follows, notifications, tokens};
use app::models::{Club, Event, Page, User};
use laravel::broadcast;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::SignedDuration;
use serde_json::{Value, json};

async fn club(app: &Application, owner: &User, name: &str, visibility: &str) -> Club {
    app.post("/clubs")
        .acting_as(owner)
        .form([("name", name), ("visibility", visibility), ("description", "Hello.")])
        .await
        .assert_redirect();
    Club::query().order_by(Club::id.desc()).first().await.unwrap().unwrap()
}

async fn member(club: &Club, fan: &User, role: &str) {
    let (club_id, user_id) = (club.id, fan.id);
    db::query!("INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, {role})")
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

/// An online screening ten days out, hosted as `host` ("" for the fan themselves).
async fn event(app: &Application, fan: &User, host: &str) -> Event {
    let starts = laravel::now().timestamp() + SignedDuration::from_hours(240);
    let day = starts.in_tz("UTC").unwrap().strftime("%Y-%m-%d").to_string();
    let mut form = vec![
        ("title", "Finale watch party".to_owned()),
        ("kind", "screening".to_owned()),
        ("format", "online".to_owned()),
        ("starts", format!("{day}T21:00")),
        ("ends", format!("{day}T23:00")),
        ("time_zone", "UTC".to_owned()),
        ("link", "https://watch.example/room".to_owned()),
    ];
    if !host.is_empty() {
        form.push(("host", host.to_owned()));
    }
    app.post("/events").acting_as(fan).form(form).await.assert_redirect();
    Event::query()
        .order_by(Event::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap()
}

async fn bell(app: &Application, fan: &User) -> Value {
    let token = tokens::issue(fan, "phone").await.unwrap();
    app.get("/api/v1/notifications").token(&token).await.assert_ok().json()["notifications"].clone()
}

fn handles(body: &Value) -> Vec<String> {
    body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|person| {
            let person = if person.get("person").is_some() {
                &person["person"]
            } else {
                person
            };
            person["handle"].as_str().unwrap().to_owned()
        })
        .collect()
}

#[laravel::test]
async fn clubs_and_pages_tell_the_people_they_concern_and_name_nobody_behind_them(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let plain = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let club = club(&app, &owner, "Night owls", "private").await;
    member(&club, &moderator, "moderator").await;
    member(&club, &plain, "member").await;

    app.post(format!("/clubs/{}/membership", club.slug))
        .acting_as(&fan)
        .form([("message", "Hi!")])
        .await
        .assert_redirect();
    for runner in [&owner, &moderator] {
        let lines = bell(&app, runner).await;
        assert_eq!(lines[0]["kind"], "club");
        assert_eq!(lines[0]["summary"], "New requests to join Night owls");
        assert_eq!(lines[0]["url"], format!("/clubs/{}/manage", club.slug));
        assert_eq!(lines[0]["actor"], json!(null));
    }
    assert_eq!(bell(&app, &plain).await, json!([]));

    app.post(format!("/clubs/{}/requests/{}/approval", club.slug, fan.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    let lines = bell(&app, &fan).await;
    assert_eq!(lines[0]["summary"], "You're in Night owls");
    assert_eq!(lines[0]["actor"], json!(null));
    // A moderator who steps down no longer sees requests they can't answer.
    let (club_id, moderator_id) = (club.id, moderator.id);
    db::query!("UPDATE club_members SET role = 'member' WHERE club_id = {club_id} AND user_id = {moderator_id}")
        .update()
        .await
        .unwrap();
    assert_eq!(bell(&app, &moderator).await, json!([]));

    // Pages: the new manager hears they can post as it; the owner hears staff's answer, with no
    // staff member named.
    let studio = page(&app, &owner, "Studio Hoshi").await;
    app.post(format!("/pages/{}/managers", studio.slug))
        .acting_as(&owner)
        .form([("handle", plain.handle.as_str())])
        .await
        .assert_redirect();
    let lines = bell(&app, &plain).await;
    assert_eq!(lines[0]["kind"], "page");
    assert_eq!(lines[0]["summary"], "You can now post as Studio Hoshi");
    assert_eq!(bell(&app, &fan).await.as_array().unwrap().len(), 1);

    let admin = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    app.post(format!("/pages/{}/verification", studio.slug))
        .acting_as(&owner)
        .form([("evidence", "https://hoshi.example links here")])
        .await
        .assert_redirect();
    app.post(format!("/desk/pages/{}/verification", studio.id))
        .acting_as(&admin)
        .form([("decision", "approve")])
        .await
        .assert_redirect();
    let lines = bell(&app, &owner).await;
    assert_eq!(lines[0]["summary"], "Studio Hoshi is verified");
    assert_eq!(lines[0]["actor"], json!(null));
    assert!(!lines.to_string().contains(&admin.handle));

    // Switched off in Settings, a kind is never stored.
    app.put("/settings/notifications")
        .acting_as(&owner)
        .json(json!({ "kind": "club", "enabled": false }))
        .await
        .assert_ok();
    let late = User::factory().create().await.unwrap();
    app.post(format!("/clubs/{}/membership", club.slug))
        .acting_as(&late)
        .await
        .assert_redirect();
    let owner_id = owner.id;
    let stored = db::query!("SELECT count(*) FROM notifications WHERE user_id = {owner_id} AND kind = 'club'")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(stored, Some(1));
}

#[laravel::test]
async fn events_tell_the_fans_who_answered_about_moves_cancellations_and_reminders(app: Application) {
    let host = User::factory().create().await.unwrap();
    let going = User::factory().create().await.unwrap();
    let quiet = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let studio = page(&app, &host, "Studio Kumo").await;
    let event = event(&app, &host, &format!("page:{}", studio.slug)).await;
    for fan in [&going, &quiet] {
        app.put(format!("/events/{}/rsvp", event.id))
            .acting_as(fan)
            .form([("status", "going")])
            .await
            .assert_redirect();
    }
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(&quiet)
        .form([("status", "going"), ("remind", "0")])
        .await
        .assert_redirect();

    // Reminders: within a day, then within the hour, each once even after it's read, and none
    // for a fan who switched them off.
    let starts = event.starts_at;
    let told = notifications::event_reminders(starts - SignedDuration::from_hours(20))
        .await
        .unwrap();
    assert_eq!(told, 1);
    assert_eq!(
        notifications::event_reminders(starts - SignedDuration::from_hours(19))
            .await
            .unwrap(),
        0
    );
    app.post("/notifications/read")
        .acting_as(&going)
        .json(json!({}))
        .await
        .assert_ok();
    assert_eq!(
        notifications::event_reminders(starts - SignedDuration::from_hours(19))
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        notifications::event_reminders(starts - SignedDuration::from_mins(30))
            .await
            .unwrap(),
        1
    );
    let lines = bell(&app, &going).await;
    assert_eq!(lines[0]["summary"], "Finale watch party starts within the hour");
    assert_eq!(lines[1]["summary"], "Finale watch party starts within a day");
    assert_eq!(lines[0]["url"], format!("/events/{}", event.id));
    assert_eq!(bell(&app, &quiet).await, json!([]));

    // A new time and a cancellation reach everyone who answered, never naming the manager behind
    // the page, and nobody else.
    let day = (starts + SignedDuration::from_hours(24))
        .in_tz("UTC")
        .unwrap()
        .strftime("%Y-%m-%d")
        .to_string();
    app.put(format!("/events/{}", event.id))
        .acting_as(&host)
        .form([
            ("title", "Finale watch party"),
            ("kind", "screening"),
            ("format", "online"),
            ("starts", format!("{day}T21:00").as_str()),
            ("ends", format!("{day}T23:00").as_str()),
            ("time_zone", "UTC"),
            ("link", "https://watch.example/room"),
        ])
        .await
        .assert_redirect();
    app.post(format!("/events/{}/cancellation", event.id))
        .acting_as(&host)
        .await
        .assert_redirect();
    for fan in [&going, &quiet] {
        let lines = bell(&app, fan).await;
        assert_eq!(lines[0]["summary"], "Finale watch party is cancelled");
        assert_eq!(lines[1]["summary"], "Finale watch party has a new time");
        assert!(!lines.to_string().contains(&host.handle));
    }
    assert_eq!(bell(&app, &stranger).await, json!([]));
    assert_eq!(bell(&app, &host).await, json!([]));
}

#[laravel::test]
async fn an_answer_sends_its_counts_live_to_the_host_and_the_fans_who_answered(app: Application) {
    let host = User::factory().create().await.unwrap();
    let first = User::factory().create().await.unwrap();
    let second = User::factory().create().await.unwrap();
    let event = event(&app, &host, "").await;
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(&first)
        .form([("status", "interested")])
        .await
        .assert_redirect();

    let broadcasts = broadcast::fake();
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(&second)
        .form([("status", "going")])
        .await
        .assert_redirect();
    let sent = broadcasts.broadcast_named("events.counts");
    assert_eq!(sent.len(), 1);
    let mut channels = sent[0].channels.clone();
    channels.sort();
    let mut expected: Vec<String> = [&host, &first, &second]
        .iter()
        .map(|fan| format!("private-users.{}", fan.id))
        .collect();
    expected.sort();
    assert_eq!(channels, expected);
    assert_eq!(
        sent[0].payload,
        json!({ "event_id": event.id, "going_count": 1, "interested_count": 1, "full": false })
    );
}

#[laravel::test]
async fn blocks_reach_friends_suggestions_members_and_events(app: Application) {
    let aiko = User::factory().create().await.unwrap();
    let ben = User::factory().create().await.unwrap();
    let viewer = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    follows::follow(&aiko, &ben).await.unwrap();
    follows::follow(&ben, &aiko).await.unwrap();
    let token = tokens::issue(&viewer, "phone").await.unwrap();
    let friends = format!("/api/v1/users/{}/friends", aiko.handle);
    assert_eq!(
        handles(&app.get(&friends).token(&token).await.assert_ok().json()),
        std::slice::from_ref(&ben.handle)
    );

    // Friends: a fan the viewer blocked drops out of someone else's friends, and a block with the
    // list's owner closes the list, on the website and in the app.
    blocks::block(&viewer, &ben).await.unwrap();
    assert!(handles(&app.get(&friends).token(&token).await.assert_ok().json()).is_empty());
    app.get(format!("/@{}/friends", aiko.handle))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("people", 0);
    blocks::block(&aiko, &viewer).await.unwrap();
    app.get(&friends).token(&token).await.assert_not_found();
    app.get(format!("/@{}/friends", aiko.handle))
        .acting_as(&viewer)
        .await
        .assert_not_found();
    app.get(format!("/@{}/friends", aiko.handle)).await.assert_ok();

    // Suggestions: never someone a block stands between, either way, or whom the fan muted.
    let me = User::factory().create().await.unwrap();
    let pal = User::factory().create().await.unwrap();
    follows::follow(&me, &pal).await.unwrap();
    follows::follow(&pal, &me).await.unwrap();
    follows::follow(&pal, &stranger).await.unwrap();
    let mine = tokens::issue(&me, "phone").await.unwrap();
    let suggested = app.get("/api/v1/me/suggestions").token(&mine).await.assert_ok().json();
    assert_eq!(handles(&suggested), std::slice::from_ref(&stranger.handle));
    blocks::block(&stranger, &me).await.unwrap();
    let suggested = app.get("/api/v1/me/suggestions").token(&mine).await.assert_ok().json();
    assert!(handles(&suggested).is_empty());

    // A club's members, as the app lists them: a fan the reader blocked is left out.
    let owner = User::factory().create().await.unwrap();
    let public = club(&app, &owner, "Mecha monthly", "public").await;
    member(&public, &viewer, "member").await;
    member(&public, &ben, "member").await;
    let members = app
        .get(format!("/api/v1/clubs/{}/members", public.slug))
        .token(&token)
        .await
        .assert_ok()
        .json();
    let listed = handles(&members);
    assert!(listed.contains(&owner.handle) && !listed.contains(&ben.handle));

    // Events: the people going leave out a blocked fan, and a fan the host blocked can't answer.
    let event = event(&app, &owner, "").await;
    for fan in [&viewer, &ben] {
        app.put(format!("/events/{}/rsvp", event.id))
            .acting_as(fan)
            .form([("status", "going")])
            .await
            .assert_redirect();
    }
    let going = app
        .get(format!("/api/v1/events/{}/going", event.id))
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(handles(&going), std::slice::from_ref(&viewer.handle));
    blocks::block(&owner, &stranger).await.unwrap();
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(&stranger)
        .form([("status", "going")])
        .await
        .assert_not_found();
}
