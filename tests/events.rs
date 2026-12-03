//! Track C (community): events. Times in UTC with the host's zone, answers and capacity, the
//! place kept for people going, club and page hosts, the app's reminders and staff suspensions.

mod support;

use app::models::{Club, Event, Page, User};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::SignedDuration;
use serde_json::{Value, json};

/// The wall-clock date `days` from now in `zone`, at `hour`:00, as a datetime-local input sends it.
fn wall(days: i64, hour: u8, zone: &str) -> String {
    let date = (laravel::now().timestamp() + SignedDuration::from_hours(24 * days))
        .in_tz(zone)
        .unwrap()
        .strftime("%Y-%m-%d")
        .to_string();
    format!("{date}T{hour:02}:00")
}

/// An online screening ten days out, 21:00 to 23:00 in Tokyo, with any fields swapped.
fn form(changes: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut fields: Vec<(&'static str, String)> = vec![
        ("title", "Finale watch party".to_owned()),
        ("kind", "screening".to_owned()),
        ("format", "online".to_owned()),
        ("starts", wall(10, 21, "Asia/Tokyo")),
        ("ends", wall(10, 23, "Asia/Tokyo")),
        ("time_zone", "Asia/Tokyo".to_owned()),
        ("link", "https://watch.example/room".to_owned()),
    ];
    for (key, value) in changes {
        match fields.iter_mut().find(|(field, _)| field == key) {
            Some(field) => field.1 = (*value).to_owned(),
            None => fields.push((key, (*value).to_owned())),
        }
    }
    fields
}

/// Puts an event up through the website, as a fan would.
async fn put_up(app: &Application, host: &User, changes: &[(&'static str, &str)]) -> Event {
    app.post("/events")
        .acting_as(host)
        .form(form(changes))
        .await
        .assert_redirect();
    Event::query()
        .order_by(Event::id.desc())
        .first()
        .await
        .unwrap()
        .expect("an event was put up")
}

async fn counts(event: &Event) -> (i32, i32) {
    let event = Event::find(event.id).await.unwrap().unwrap();
    (event.going_count, event.interested_count)
}

async fn answer(app: &Application, event: &Event, fan: &User, status: &str) -> TestResponse {
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(fan)
        .form([("status", status)])
        .await
}

async fn audited(event: &Event) -> Option<String> {
    let event_id = event.id;
    db::query!(
        "SELECT string_agg(action, ',' ORDER BY id) FROM audit_logs WHERE subject_type = 'event' AND subject_id = {event_id}"
    )
    .scalar::<String>()
    .await
    .unwrap()
}

#[laravel::test]
async fn a_fan_puts_up_an_event_kept_in_utc(app: Application) {
    let host = User::factory().create().await.unwrap();
    let reader = User::factory().create().await.unwrap();

    app.post("/events").form(form(&[])).await.assert_redirect_to("/login");
    let tomorrow = wall(1, 21, "Asia/Tokyo");
    let long = wall(18, 21, "Asia/Tokyo");
    let yesterday = wall(-1, 21, "Asia/Tokyo");
    let far = wall(800, 21, "Asia/Tokyo");
    let far_end = wall(800, 23, "Asia/Tokyo");
    for (field, changes) in [
        ("title", vec![("title", "Hi")]),
        ("ends", vec![("ends", tomorrow.as_str())]),
        ("ends", vec![("ends", long.as_str())]),
        ("starts", vec![("starts", "tomorrow at nine")]),
        (
            "starts",
            vec![("starts", yesterday.as_str()), ("ends", tomorrow.as_str())],
        ),
        ("starts", vec![("starts", far.as_str()), ("ends", far_end.as_str())]),
        ("time_zone", vec![("time_zone", "Mars/Olympus")]),
        ("link", vec![("link", "http://watch.example/room")]),
        ("city", vec![("format", "in_person"), ("city", "  ")]),
        ("kind", vec![("kind", "rave")]),
        ("capacity", vec![("capacity", "0")]),
    ] {
        // A fresh fan each time, so the start throttle doesn't trip.
        let fan = User::factory().create().await.unwrap();
        app.post("/events")
            .acting_as(&fan)
            .form(form(&changes))
            .await
            .assert_invalid(&[field]);
    }

    let starts = wall(10, 21, "Asia/Tokyo");
    let event = put_up(
        &app,
        &host,
        &[("description", "We start at nine sharp.\n\nBring snacks.")],
    )
    .await;
    // 21:00 in Tokyo is 12:00 UTC: the stored time is UTC, with the zone beside it.
    let event_id = event.id;
    let stored = db::query!("SELECT to_char(starts_at, 'YYYY-MM-DD\"T\"HH24:MI') FROM events WHERE id = {event_id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored, format!("{}T12:00", &starts[..10]));
    assert_eq!(
        (event.time_zone.as_str(), event.online, event.club_id),
        ("Asia/Tokyo", true, None)
    );

    app.get(format!("/events/{event_id}"))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Show")
        .equals("event.title", "Finale watch party")
        .equals("event.starts_at", format!("{}T12:00:00Z", &starts[..10]))
        .equals("event.starts_local", starts.as_str())
        .equals("event.host.kind", "fan")
        .equals("event.host.slug", host.handle.as_str())
        .equals("event.link", "https://watch.example/room")
        .equals("event.can_manage", false)
        .equals("going", json!([]));
    // Guests read events too.
    app.get("/events")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Index")
        .equals("events.0.id", event_id)
        .equals("events.0.rsvp", Value::Null);
    app.get("/events?kind=meetup")
        .await
        .assert_inertia()
        .equals("events", json!([]));
    app.get("/events?format=in_person")
        .await
        .assert_inertia()
        .equals("events", json!([]));

    // The host edits it; moving the time keeps it in the zone they pick.
    let later = wall(11, 20, "Europe/London");
    let later_end = wall(11, 22, "Europe/London");
    app.get(format!("/events/{event_id}/edit"))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Edit")
        .equals("event.can_manage", true);
    app.put(format!("/events/{event_id}"))
        .acting_as(&host)
        .form(form(&[
            ("title", "Finale watch party (moved)"),
            ("starts", later.as_str()),
            ("ends", later_end.as_str()),
            ("time_zone", "Europe/London"),
            ("capacity", "30"),
        ]))
        .await
        .assert_redirect_to(format!("/events/{event_id}"));
    let event = Event::find(event_id).await.unwrap().unwrap();
    assert_eq!(
        (event.title.as_str(), event.time_zone.as_str(), event.capacity),
        ("Finale watch party (moved)", "Europe/London", Some(30))
    );
    app.get(format!("/events/{event_id}"))
        .acting_as(&host)
        .await
        .assert_inertia()
        .equals("event.starts_local", later.as_str());
}

#[laravel::test]
async fn the_place_is_kept_for_people_going(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();
    let event = put_up(
        &app,
        &host,
        &[
            ("kind", "meetup"),
            ("format", "in_person"),
            ("city", "Osaka"),
            ("venue", "Lantern Café, upstairs"),
            ("address", "1-2-3 Namba, Chuo-ku"),
            ("where_for_going", "true"),
        ],
    )
    .await;
    assert_eq!((event.link.as_deref(), event.city.as_deref()), (None, Some("Osaka")));
    let path = format!("/events/{}", event.id);

    for response in [app.get(&path).await, app.get(&path).acting_as(&outsider).await] {
        response
            .assert_ok()
            .assert_dont_see("Namba")
            .assert_dont_see("Lantern")
            .assert_inertia()
            .equals("event.city", "Osaka")
            .equals("event.place_hidden", true)
            .equals("event.venue", Value::Null)
            .equals("event.address", Value::Null)
            .equals("event.can_see_going", false);
    }
    let token = app::actions::tokens::issue(&outsider, "test phone").await.unwrap();
    app.get(format!("/api/v1{path}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_dont_see("Namba")
        .assert_json_path("event.address", Value::Null);
    // Interested isn't going.
    answer(&app, &event, &fan, "interested").await.assert_redirect();
    app.get(&path)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("event.place_hidden", true)
        .equals("event.rsvp", "interested");
    answer(&app, &event, &fan, "going").await.assert_redirect();
    app.get(&path)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("event.place_hidden", false)
        .equals("event.venue", "Lantern Café, upstairs")
        .equals("event.address", "1-2-3 Namba, Chuo-ku")
        .equals("event.can_see_going", true)
        .equals("going.0.handle", fan.handle.as_str());
    app.get(&path)
        .acting_as(&host)
        .await
        .assert_inertia()
        .equals("event.address", "1-2-3 Namba, Chuo-ku")
        .equals("event.rsvp", Value::Null);
    // Taking it back hides the place again.
    app.delete(format!("{path}/rsvp"))
        .acting_as(&fan)
        .await
        .assert_redirect();
    app.get(&path)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("event.place_hidden", true);
    assert_eq!(counts(&event).await, (0, 0));
}

#[laravel::test]
async fn capacity_and_counts_stay_exact(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fans = User::factory().count(4).create().await.unwrap();
    let event = put_up(&app, &host, &[("capacity", "2")]).await;

    answer(&app, &event, &fans[0], "going").await.assert_redirect();
    // A double submit counts once.
    answer(&app, &event, &fans[0], "going").await.assert_redirect();
    answer(&app, &event, &fans[1], "going").await.assert_redirect();
    answer(&app, &event, &fans[2], "going")
        .await
        .assert_invalid(&["status"]);
    answer(&app, &event, &fans[2], "interested").await.assert_redirect();
    answer(&app, &event, &fans[3], "maybe")
        .await
        .assert_invalid(&["status"]);
    assert_eq!(counts(&event).await, (2, 1));
    app.get(format!("/events/{}", event.id))
        .acting_as(&fans[2])
        .await
        .assert_inertia()
        .equals("event.full", true)
        .equals("event.going_count", 2);

    // Moving between answers moves the counts; a freed place can be taken.
    answer(&app, &event, &fans[0], "interested").await.assert_redirect();
    assert_eq!(counts(&event).await, (1, 2));
    answer(&app, &event, &fans[2], "going").await.assert_redirect();
    assert_eq!(counts(&event).await, (2, 1));

    // The host can lower the capacity below who's going; nobody is turned away.
    let event_id = event.id;
    app.put(format!("/events/{event_id}"))
        .acting_as(&host)
        .form(form(&[("capacity", "1")]))
        .await
        .assert_redirect();
    assert_eq!(counts(&event).await, (2, 1));
    answer(&app, &event, &fans[0], "going")
        .await
        .assert_invalid(&["status"]);

    // A banned fan's answer stays in the count but drops out of the list.
    let banned_id = fans[1].id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {banned_id}")
        .update()
        .await
        .unwrap();
    app.get(format!("/events/{event_id}"))
        .acting_as(&host)
        .await
        .assert_inertia()
        .equals("event.going_count", 2)
        .equals("going", json!([app::http::resources::PersonSummary::from(&fans[2])]));
    let event = Event::find(event_id).await.unwrap().unwrap();
    assert_eq!((event.going_count, event.interested_count), (2, 1));
}

#[laravel::test]
async fn club_and_page_events_follow_their_host(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let member = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();

    app.post("/clubs")
        .acting_as(&owner)
        .form([
            ("name", "Night Owls Screening Club"),
            ("visibility", "private"),
            ("description", "Late shows."),
        ])
        .await
        .assert_redirect();
    let club = Club::query().order_by(Club::id.desc()).first().await.unwrap().unwrap();
    for (fan, role) in [(&moderator, "moderator"), (&member, "member")] {
        let (club_id, user_id) = (club.id, fan.id);
        db::query!("INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, {role})")
            .statement()
            .await
            .unwrap();
    }
    let as_club = format!("club:{}", club.slug);

    // Plain members can't speak for the club; moderators can, and the club is the host.
    app.post("/events")
        .acting_as(&member)
        .form(form(&[("host", as_club.as_str())]))
        .await
        .assert_invalid(&["host"]);
    app.get("/events/new")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("hosts.0.value", as_club.as_str());
    let event = put_up(
        &app,
        &moderator,
        &[("host", as_club.as_str()), ("title", "Members' midnight movie")],
    )
    .await;
    assert_eq!(event.club_id, Some(club.id));
    let path = format!("/events/{}", event.id);

    app.get(&path)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_dont_see(&moderator.handle)
        .assert_inertia()
        .equals("event.host.kind", "club")
        .equals("event.host.slug", club.slug.as_str())
        .equals("event.can_manage", false);
    // A private club's events are for its members.
    app.get(&path).acting_as(&outsider).await.assert_not_found();
    app.get(&path).await.assert_not_found();
    answer(&app, &event, &outsider, "going").await.assert_not_found();
    app.get("/events")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .equals("events", json!([]));
    app.get("/events")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("events.0.id", event.id);
    // The club's page lists it for members, and not for anyone outside.
    app.get(format!("/clubs/{}", club.slug))
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("events.0.id", event.id);
    app.get(format!("/clubs/{}", club.slug))
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .equals("readable", false)
        .equals("events", json!([]));
    // The club's owner runs it too, though someone else made it.
    app.get(format!("{path}/edit")).acting_as(&owner).await.assert_ok();
    app.get(format!("{path}/edit"))
        .acting_as(&member)
        .await
        .assert_forbidden();

    // A page's event is gone while the page is suspended, for its managers too.
    app.post("/pages")
        .acting_as(&owner)
        .form([("name", "Lantern Fox Pictures"), ("kind", "studio")])
        .await
        .assert_redirect();
    let page = Page::query().order_by(Page::id.desc()).first().await.unwrap().unwrap();
    let as_page = format!("page:{}", page.slug);
    let page_event = put_up(&app, &owner, &[("host", as_page.as_str())]).await;
    app.get(format!("/events/{}", page_event.id))
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .equals("event.host.kind", "page")
        .equals("event.host.name", "Lantern Fox Pictures");
    app.get(format!("/pages/{}", page.slug))
        .await
        .assert_inertia()
        .equals("events.0.id", page_event.id);
    let page_id = page.id;
    db::query!("UPDATE pages SET suspended_at = now() WHERE id = {page_id}")
        .update()
        .await
        .unwrap();
    app.get(format!("/events/{}", page_event.id))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post("/events")
        .acting_as(&owner)
        .form(form(&[("host", as_page.as_str())]))
        .await
        .assert_invalid(&["host"]);

    // A banned host's own events go with them.
    let fan_event = put_up(&app, &outsider, &[]).await;
    let outsider_id = outsider.id;
    db::query!("UPDATE users SET banned_at = now() WHERE id = {outsider_id}")
        .update()
        .await
        .unwrap();
    app.get(format!("/events/{}", fan_event.id))
        .acting_as(&member)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn cancelled_and_finished_events_take_no_answers(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let event = put_up(&app, &host, &[]).await;
    let ended = put_up(&app, &host, &[("title", "Last week's meetup")]).await;
    answer(&app, &event, &fan, "going").await.assert_redirect();

    app.post(format!("/events/{}/cancellation", event.id))
        .acting_as(&host)
        .await
        .assert_redirect();
    // A second cancel changes nothing.
    app.post(format!("/events/{}/cancellation", event.id))
        .acting_as(&host)
        .await
        .assert_redirect();
    answer(&app, &event, &fan, "interested")
        .await
        .assert_invalid(&["status"]);
    app.put(format!("/events/{}", event.id))
        .acting_as(&host)
        .form(form(&[]))
        .await
        .assert_invalid(&["title"]);
    // Still readable, marked as cancelled, with the counts as they were; gone from lists.
    app.get(format!("/events/{}", event.id))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("event.cancelled", true)
        .equals("event.going_count", 1);
    app.get("/events?mine=1")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("mine", true)
        .equals("events", json!([]));

    let ended_id = ended.id;
    db::query!(
        "UPDATE events SET starts_at = (now() AT TIME ZONE 'UTC') - interval '3 hours', ends_at = (now() AT TIME ZONE 'UTC') - interval '1 hour' WHERE id = {ended_id}"
    )
    .update()
    .await
    .unwrap();
    answer(&app, &ended, &fan, "going").await.assert_invalid(&["status"]);
    app.get("/events")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("events", json!([]));
    // Under way, ending in two hours UTC: still listed and still taking answers, whatever zone
    // the database server runs in.
    db::query!(
        "UPDATE events SET starts_at = (now() AT TIME ZONE 'UTC') - interval '1 hour', \
                ends_at = (now() AT TIME ZONE 'UTC') + interval '2 hours' WHERE id = {ended_id}"
    )
    .update()
    .await
    .unwrap();
    app.get("/events")
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("events.0.id", ended_id)
        .equals("events.0.ended", false);
    answer(&app, &ended, &fan, "going").await.assert_redirect();
    db::query!(
        "UPDATE events SET starts_at = (now() AT TIME ZONE 'UTC') - interval '3 hours', \
                ends_at = (now() AT TIME ZONE 'UTC') - interval '1 hour' WHERE id = {ended_id}"
    )
    .update()
    .await
    .unwrap();
    app.get(format!("/events/{ended_id}"))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("event.ended", true);
}

#[laravel::test]
async fn the_app_answers_events_and_schedules_reminders(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let host_token = app::actions::tokens::issue(&host, "test phone").await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    let created = app
        .post("/api/v1/events")
        .token(&host_token)
        .json(json!({
            "title": "Cosplay day at the river",
            "kind": "cosplay",
            "format": "in_person",
            "starts": wall(10, 10, "Asia/Kolkata"),
            "ends": wall(10, 17, "Asia/Kolkata"),
            "time_zone": "Asia/Kolkata",
            "city": "Pune",
            "capacity": 40,
        }))
        .await;
    created
        .assert_ok()
        .assert_json_path("event.city", "Pune")
        .assert_json_path("event.can_manage", true)
        .assert_json_path("event.capacity", 40);
    let id = created.json()["event"]["id"].as_i64().unwrap();
    let starts = Event::find(id).await.unwrap().unwrap().starts_at.as_second();

    app.get("/api/v1/events?kind=cosplay&format=in_person")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.id", id)
        .assert_json_path("next", Value::Null);
    app.get("/api/v1/me/event-hosts")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);
    app.put(format!("/api/v1/events/{id}/rsvp"))
        .token(&token)
        .json(json!({ "status": "going" }))
        .await
        .assert_ok()
        .assert_json_path("rsvp", "going")
        .assert_json_path("remind", true)
        .assert_json_path("going_count", 1)
        .assert_json_path("full", false);
    // A retry lands in the same place.
    app.put(format!("/api/v1/events/{id}/rsvp"))
        .token(&token)
        .json(json!({ "status": "going" }))
        .await
        .assert_ok()
        .assert_json_path("going_count", 1);
    app.get("/api/v1/me/events")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.id", id)
        .assert_json_path("data.0.remind", true)
        .assert_json_count_at("data.0.reminders", 2)
        .assert_json_path("data.0.reminders.0.kind", "day_before")
        .assert_json_path("data.0.reminders.0.key", format!("event-{id}-day_before-{starts}"))
        .assert_json_path("data.0.reminders.1.key", format!("event-{id}-hour_before-{starts}"));
    app.get(format!("/api/v1/events/{id}/going"))
        .token(&host_token)
        .await
        .assert_ok()
        .assert_json_path("data.0.handle", fan.handle.as_str());

    // Reminders off: the answer stays, the reminders go.
    app.put(format!("/api/v1/events/{id}/rsvp"))
        .token(&token)
        .json(json!({ "status": "going", "remind": false }))
        .await
        .assert_ok()
        .assert_json_path("remind", false);
    app.get("/api/v1/me/events")
        .token(&token)
        .await
        .assert_json_path("data.0.remind", false)
        .assert_json_count_at("data.0.reminders", 0);

    // Cancelling clears it from the app's list, so the app cancels what it scheduled.
    app.post(format!("/api/v1/events/{id}/cancellation"))
        .token(&host_token)
        .await
        .assert_ok()
        .assert_json_path("event.cancelled", true);
    app.get("/api/v1/me/events")
        .token(&token)
        .await
        .assert_json_count_at("data", 0);
    app.delete(format!("/api/v1/events/{id}/rsvp"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("rsvp", Value::Null)
        .assert_json_path("going_count", 0);
}

#[laravel::test]
async fn staff_suspend_events_and_it_is_audited(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let helper = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    support::grant(&helper, "support").await;
    let event = put_up(
        &app,
        &host,
        &[
            ("format", "in_person"),
            ("city", "Kyoto"),
            ("address", "Secret street 9"),
            ("where_for_going", "true"),
        ],
    )
    .await;
    answer(&app, &event, &fan, "going").await.assert_redirect();
    let desk = format!("/desk/events/{}", event.id);

    app.get("/desk/events").acting_as(&fan).await.assert_not_found();
    app.get("/desk/events").acting_as(&helper).await.assert_forbidden();
    app.post(format!("{desk}/suspension"))
        .acting_as(&helper)
        .form([("reason", "Nope")])
        .await
        .assert_forbidden();
    app.get("/desk/events?state=upcoming")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Desk/Events/Index")
        .equals("events.0.id", event.id)
        .equals("events.0.made_by", host.handle.as_str());
    // Staff see the private address.
    app.get(&desk)
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Desk/Events/Show")
        .equals("event.detail.address", "Secret street 9")
        .equals("going.0.handle", fan.handle.as_str());

    app.post(format!("{desk}/suspension"))
        .acting_as(&moderator)
        .form([("reason", "Ticket scam")])
        .await
        .assert_redirect();
    for viewer in [&host, &fan] {
        app.get(format!("/events/{}", event.id))
            .acting_as(viewer)
            .await
            .assert_not_found();
    }
    answer(&app, &event, &fan, "interested").await.assert_not_found();
    app.get("/desk/events?state=suspended")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("events.0.suspended", true);
    app.get(&desk)
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("event.suspension.reason", "Ticket scam");

    app.delete(format!("{desk}/suspension"))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    app.get(format!("/events/{}", event.id))
        .acting_as(&fan)
        .await
        .assert_ok();
    assert_eq!(
        audited(&event).await.as_deref(),
        Some("event.suspended,event.unsuspended")
    );
}

const WEB_WRITES: [(&str, &str); 5] = [
    ("POST", "/events"),
    ("PUT", "/events/{event}"),
    ("POST", "/events/{event}/cancellation"),
    ("PUT", "/events/{event}/rsvp"),
    ("DELETE", "/events/{event}/rsvp"),
];

const API_ROUTES: [(&str, &str); 10] = [
    ("GET", "/api/v1/events"),
    ("GET", "/api/v1/me/events"),
    ("GET", "/api/v1/me/event-hosts"),
    ("POST", "/api/v1/events"),
    ("GET", "/api/v1/events/{event}"),
    ("GET", "/api/v1/events/{event}/going"),
    ("PUT", "/api/v1/events/{event}"),
    ("POST", "/api/v1/events/{event}/cancellation"),
    ("PUT", "/api/v1/events/{event}/rsvp"),
    ("DELETE", "/api/v1/events/{event}/rsvp"),
];

#[laravel::test]
async fn nobody_else_runs_an_event(app: Application) {
    let host = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let suspended = User::factory().create().await.unwrap();
    let event = put_up(&app, &host, &[("capacity", "5")]).await;
    let own = put_up(&app, &suspended, &[("title", "Suspended fan's own event")]).await;
    let other_token = app::actions::tokens::issue(&other, "test phone").await.unwrap();
    let token = app::actions::tokens::issue(&suspended, "test phone").await.unwrap();
    let suspended_id = suspended.id;
    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {suspended_id}")
        .update()
        .await
        .unwrap();
    // `acting_as` hands the handler this very struct, so load it again as the server would.
    let suspended = User::find(suspended_id).await.unwrap().unwrap();

    // Another fan's id in the path: they can read and answer, never run it.
    let path = format!("/events/{}", event.id);
    app.get(format!("{path}/edit"))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.put(&path)
        .acting_as(&other)
        .form(form(&[("title", "Taken over")]))
        .await
        .assert_forbidden();
    app.post(format!("{path}/cancellation"))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.put(format!("/api/v1{path}"))
        .token(&other_token)
        .json(
            form(&[("title", "Taken over")])
                .into_iter()
                .collect::<std::collections::HashMap<_, _>>(),
        )
        .await
        .assert_forbidden();
    app.post(format!("/api/v1{path}/cancellation"))
        .token(&other_token)
        .await
        .assert_forbidden();
    app.get(format!("/api/v1{path}/going"))
        .token(&other_token)
        .await
        .assert_forbidden();
    app.get("/events/999999").acting_as(&other).await.assert_not_found();
    app.get("/api/v1/events/999999")
        .token(&other_token)
        .await
        .assert_not_found();

    // Guests and suspended fans touch nothing, even their own event.
    for target in [&event, &own] {
        let fill = |path: &str| path.replace("{event}", &target.id.to_string());
        for (method, path) in WEB_WRITES {
            let path = fill(path);
            for suspended_fan in [false, true] {
                let request = match method {
                    "POST" => app.post(&path),
                    "PUT" => app.put(&path),
                    _ => app.delete(&path),
                };
                let request = if suspended_fan {
                    request.acting_as(&suspended)
                } else {
                    request
                };
                request
                    .form(form(&[("status", "going")]))
                    .await
                    .assert_redirect_to("/login");
            }
        }
        for path in ["/events/new".to_owned(), fill("/events/{event}/edit")] {
            app.get(&path).await.assert_redirect_to("/login");
            app.get(&path).acting_as(&suspended).await.assert_redirect_to("/login");
        }
        for (method, path) in API_ROUTES {
            let path = fill(path);
            for with_token in [false, true] {
                let request = match method {
                    "GET" => app.get(&path),
                    "POST" => app.post(&path),
                    "PUT" => app.put(&path),
                    _ => app.delete(&path),
                };
                let request = if with_token { request.token(&token) } else { request };
                request
                    .json(json!({ "status": "going", "title": "Taken over" }))
                    .await
                    .assert_status(401);
            }
        }
    }
    // track B: a blocked fan's attempts go here once blocking exists

    // Nothing moved.
    for (target, title) in [(&event, "Finale watch party"), (&own, "Suspended fan's own event")] {
        let target = Event::find(target.id).await.unwrap().unwrap();
        assert_eq!(
            (target.title.as_str(), target.going_count, target.cancelled_at.is_none()),
            (title, 0, true)
        );
    }
}

#[laravel::test]
async fn answering_again_keeps_reminders_off(app: Application) {
    let host = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let event = put_up(&app, &host, &[]).await;
    app.put(format!("/events/{}/rsvp", event.id))
        .acting_as(&fan)
        .form([("status", "going"), ("remind", "0")])
        .await
        .assert_redirect();
    answer(&app, &event, &fan, "interested").await.assert_redirect();
    let (event_id, user_id) = (event.id, fan.id);
    let remind = db::query!("SELECT remind FROM event_rsvps WHERE event_id = {event_id} AND user_id = {user_id}")
        .scalar::<bool>()
        .await
        .unwrap();
    assert_eq!(remind, Some(false));
}
