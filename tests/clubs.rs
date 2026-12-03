mod support;

use app::models::{Club, Post, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

/// Starts a club through the website, as a fan would.
async fn start(app: &Application, owner: &User, name: &str, visibility: &str) -> Club {
    app.post("/clubs")
        .acting_as(owner)
        .form([
            ("name", name),
            ("visibility", visibility),
            ("description", "A place for us."),
        ])
        .await
        .assert_redirect();
    Club::query()
        .order_by(Club::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a club was started")
}

async fn member(club: &Club, fan: &User, role: &str) {
    let (club_id, user_id) = (club.id, fan.id);
    db::query!("INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, {role})")
        .statement()
        .await
        .unwrap();
    db::query!("UPDATE clubs SET members_count = members_count + 1 WHERE id = {club_id}")
        .update()
        .await
        .unwrap();
}

async fn role_of(club: &Club, fan: &User) -> Option<String> {
    let (club_id, user_id) = (club.id, fan.id);
    db::query!("SELECT role FROM club_members WHERE club_id = {club_id} AND user_id = {user_id}")
        .scalar::<String>()
        .await
        .unwrap()
}

async fn latest_post() -> Post {
    Post::query().order_by(Post::id.desc()).first().await.unwrap().unwrap()
}

async fn picture_path(post: &Post) -> String {
    let id = post.id;
    db::query!("SELECT path FROM post_images WHERE post_id = {id}")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn a_fan_starts_a_club_and_owns_it(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let another = User::factory().create().await.unwrap();

    app.post("/clubs")
        .form([("name", "Night owls"), ("visibility", "public")])
        .await
        .assert_redirect_to("/login");

    let club = start(&app, &owner, "  Frieren   Rewatch\u{200B} ", "public").await;
    assert_eq!(
        (club.slug.as_str(), club.name.as_str()),
        ("frieren-rewatch", "Frieren Rewatch")
    );
    assert_eq!(club.members_count, 1);
    assert_eq!(role_of(&club, &owner).await.as_deref(), Some("owner"));

    // The same name again gets a number; a name with no Latin letters gets a short random slug.
    let again = start(&app, &owner, "Frieren rewatch", "public").await;
    assert_eq!(again.slug, "frieren-rewatch-2");
    let native = start(&app, &another, "葬送のフリーレン", "private").await;
    assert!(native.slug.starts_with("club-") || native.slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));

    app.post("/clubs")
        .acting_as(&another)
        .form([("name", "ab"), ("visibility", "public")])
        .await
        .assert_invalid(&["name"]);
    app.post("/clubs")
        .acting_as(&another)
        .form([("name", "Secret society"), ("visibility", "hidden")])
        .await
        .assert_invalid(&["visibility"]);

    app.get(format!("/clubs/{}", club.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Clubs/Show")
        .equals("club.name", "Frieren Rewatch")
        .equals("readable", true)
        .equals("team.0.role", "owner")
        .equals("team.0.person.handle", owner.handle.as_str())
        .missing("team.0.person.email");
}

#[laravel::test]
async fn a_public_club_lets_anyone_in_and_the_owner_cannot_walk_away(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Mecha monthly", "public").await;
    let page = format!("/clubs/{}", club.slug);
    let membership = format!("{page}/membership");

    app.post(&membership).await.assert_redirect_to("/login");
    app.post(&membership).acting_as(&fan).await.assert_redirect();
    assert_eq!(role_of(&club, &fan).await.as_deref(), Some("member"));
    app.get(&page)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("standing.role", "member")
        .equals("club.members_count", 2)
        .equals("requests_count", json!(null));

    app.post("/posts")
        .acting_as(&fan)
        .form([
            ("body", "Episode 4 of the new one was a treat."),
            ("club", club.slug.as_str()),
        ])
        .await
        .assert_redirect_to(&page);
    let post = latest_post().await;
    app.get(&page)
        .await
        .assert_inertia()
        .equals("posts.0.id", post.id)
        .equals("posts.0.club.slug", club.slug.as_str());
    // Club posts stay in their club: not on the author's profile.
    app.get(format!("/@{}", fan.handle))
        .await
        .assert_inertia()
        .has_count("posts", 0);

    app.delete(&membership).acting_as(&fan).await.assert_redirect();
    assert_eq!(role_of(&club, &fan).await, None);

    // A non-member can't post in it.
    app.post("/posts")
        .acting_as(&fan)
        .form([("body", "Let me in"), ("club", club.slug.as_str())])
        .await
        .assert_invalid(&["club"]);
    // The owner has to hand the club over first.
    app.delete(&membership)
        .acting_as(&owner)
        .await
        .assert_invalid(&["membership"]);
    assert_eq!(role_of(&club, &owner).await.as_deref(), Some("owner"));
}

#[laravel::test]
async fn a_private_clubs_posts_stay_inside_through_every_path(app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let owner = User::factory().create().await.unwrap();
    let insider = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Spoiler den", "private").await;
    member(&club, &insider, "member").await;

    app.post("/posts")
        .acting_as(&insider)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "The twist in the finale"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let path = picture_path(&post).await;
    // The picture never touched the public disk.
    public.assert_missing(&path).await;
    private.assert_exists(&path).await;
    let picture = format!("/p/{}/pictures/0", post.id);

    // Members read it, and its picture through an address that checks.
    app.get(format!("/p/{}", post.id))
        .acting_as(&insider)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("post.club.slug", club.slug.as_str())
        .equals("post.pictures.0.url", picture.as_str());
    app.get(&picture).acting_as(&owner).await.assert_ok();

    // Everyone else: the club's name and nothing more, and not found on every other path.
    let page = format!("/clubs/{}", club.slug);
    for viewer in [None, Some(&outsider)] {
        let request = app.get(&page);
        let request = match viewer {
            Some(viewer) => request.acting_as(viewer),
            None => request,
        };
        request
            .await
            .assert_ok()
            .assert_inertia()
            .equals("club.name", "Spoiler den")
            .equals("readable", false)
            .has_count("posts", 0)
            .has_count("notices", 0)
            .has_count("team", 0);
    }
    assert!(!app.get(&page).acting_as(&outsider).await.text().contains("twist"));
    app.get(format!("/p/{}", post.id)).await.assert_not_found();
    app.get(format!("/p/{}", post.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get(&picture).await.assert_not_found();
    app.get(&picture).acting_as(&outsider).await.assert_not_found();
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&outsider)
        .form([("body", "Sneaky")])
        .await
        .assert_not_found();
    app.get(format!("/@{}", insider.handle))
        .await
        .assert_inertia()
        .has_count("posts", 0);

    let token = app::actions::tokens::issue(&outsider, "test phone").await.unwrap();
    app.get(format!("/api/v1/posts/{}", post.id))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/posts/{}/comments", post.id))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/posts/{}/pictures/0", post.id))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/clubs/{}/posts", club.slug))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/clubs/{}/members", club.slug))
        .token(&token)
        .await
        .assert_not_found();
    app.get(format!("/api/v1/users/{}/posts", insider.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("posts", 0);
    app.get(format!("/api/v1/clubs/{}", club.slug))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("readable", false)
        .assert_json_count_at("notices", 0)
        .assert_json_count_at("team", 0);

    // Leaving closes the door again.
    let insider_token = app::actions::tokens::issue(&insider, "test phone").await.unwrap();
    app.get(format!("/api/v1/posts/{}/pictures/0", post.id))
        .token(&insider_token)
        .await
        .assert_ok();
    app.delete(format!("{page}/membership"))
        .acting_as(&owner)
        .await
        .assert_invalid(&["membership"]);
    let (club_id, insider_id) = (club.id, insider.id);
    db::query!("DELETE FROM club_members WHERE club_id = {club_id} AND user_id = {insider_id}")
        .delete()
        .await
        .unwrap();
    // A former member loses the club's posts, their own included.
    app.get(format!("/p/{}", post.id))
        .acting_as(&insider)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn joining_a_private_club_is_by_request_and_only_moderators_answer(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let plain = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Quiet corner", "private").await;
    let other = start(&app, &owner, "Another corner", "private").await;
    member(&club, &moderator, "moderator").await;
    member(&club, &plain, "member").await;
    let page = format!("/clubs/{}", club.slug);

    app.post(format!("{page}/membership"))
        .acting_as(&fan)
        .form([("message", "I loved the manga.")])
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &fan).await, None);
    app.get(&page)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("standing.requested", true);

    let approval = format!("{page}/requests/{}/approval", fan.id);
    app.post(&approval).acting_as(&fan).await.assert_not_found();
    app.post(&approval).acting_as(&plain).await.assert_not_found();
    app.get(format!("{page}/manage"))
        .acting_as(&plain)
        .await
        .assert_not_found();
    // A moderator of another club can't answer this club's requests through their own.
    app.post(format!("/clubs/{}/requests/{}/approval", other.slug, fan.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.get(format!("{page}/manage"))
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Clubs/Manage")
        .equals("requests.0.person.handle", fan.handle.as_str())
        .equals("requests.0.message", "I loved the manga.");
    app.post(&approval).acting_as(&moderator).await.assert_redirect();
    assert_eq!(role_of(&club, &fan).await.as_deref(), Some("member"));
    app.get(&page)
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("readable", true);

    // Declining.
    let late = User::factory().create().await.unwrap();
    app.post(format!("{page}/membership"))
        .acting_as(&late)
        .await
        .assert_redirect();
    app.delete(format!("{page}/requests/{}", late.id))
        .acting_as(&plain)
        .await
        .assert_not_found();
    app.delete(format!("{page}/requests/{}", late.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    app.post(format!("{page}/requests/{}/approval", late.id))
        .acting_as(&moderator)
        .await
        .assert_not_found();
    assert_eq!(role_of(&club, &late).await, None);
}

#[laravel::test]
async fn roles_decide_who_runs_the_club(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let other_moderator = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Shonen jump", "public").await;
    let other = start(&app, &owner, "Seinen", "public").await;
    member(&club, &moderator, "moderator").await;
    member(&club, &other_moderator, "moderator").await;
    member(&club, &fan, "member").await;
    let page = format!("/clubs/{}", club.slug);

    // Only the owner names moderators or changes settings.
    app.put(format!("{page}/members/{}", fan.id))
        .acting_as(&moderator)
        .form([("role", "moderator")])
        .await
        .assert_forbidden();
    app.put(&page)
        .acting_as(&moderator)
        .form([("name", "Taken over"), ("visibility", "private")])
        .await
        .assert_forbidden();
    app.put(format!("{page}/members/{}", fan.id))
        .acting_as(&owner)
        .form([("role", "owner")])
        .await
        .assert_invalid(&["role"]);
    app.put(format!("{page}/members/{}", fan.id))
        .acting_as(&fan)
        .form([("role", "moderator")])
        .await
        .assert_not_found();

    // Moderators remove members, not the owner or each other.
    app.delete(format!("{page}/members/{}", owner.id))
        .acting_as(&moderator)
        .await
        .assert_forbidden();
    app.delete(format!("{page}/members/{}", other_moderator.id))
        .acting_as(&moderator)
        .await
        .assert_forbidden();
    app.delete(format!("{page}/members/{}", fan.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &fan).await, None);

    // Notices: moderators post; members can't; another club's notice isn't reachable from here.
    app.post(format!("{page}/notices"))
        .acting_as(&moderator)
        .form([
            ("title", "Watch party Friday"),
            ("body", "Episode 12 at 9 pm JST."),
            ("pinned", "1"),
        ])
        .await
        .assert_redirect();
    app.post(format!("/clubs/{}/notices", other.slug))
        .acting_as(&moderator)
        .form([("title", "Hi"), ("body", "Hello")])
        .await
        .assert_not_found();
    app.get(&page)
        .await
        .assert_inertia()
        .equals("notices.0.title", "Watch party Friday")
        .equals("notices.0.pinned", true);
    let other_id = other.id;
    let foreign = db::query!(
        "INSERT INTO club_notices (club_id, title, body) VALUES ({other_id}, 'Elsewhere', 'Not yours') RETURNING id"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap();
    app.delete(format!("{page}/notices/{foreign}"))
        .acting_as(&moderator)
        .await
        .assert_not_found();

    // Handing over: moderators can't; the owner can, and stays on as a moderator.
    app.post(format!("{page}/owner"))
        .acting_as(&moderator)
        .form([("user", moderator.id.to_string().as_str())])
        .await
        .assert_forbidden();
    let outsider = User::factory().create().await.unwrap();
    app.post(format!("{page}/owner"))
        .acting_as(&owner)
        .form([("user", outsider.id.to_string().as_str())])
        .await
        .assert_not_found();
    app.post(format!("{page}/owner"))
        .acting_as(&owner)
        .form([("user", moderator.id.to_string().as_str())])
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &moderator).await.as_deref(), Some("owner"));
    assert_eq!(role_of(&club, &owner).await.as_deref(), Some("moderator"));
}

#[laravel::test]
async fn turning_a_club_private_takes_its_pictures_off_the_public_disk(app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let owner = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Fan art fridays", "public").await;
    app.post("/posts")
        .acting_as(&owner)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "My sketch"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let path = picture_path(&post).await;
    public.assert_exists(&path).await;

    app.put(format!("/clubs/{}", club.slug))
        .acting_as(&owner)
        .form([("name", "Fan art fridays"), ("visibility", "private")])
        .await
        .assert_redirect();
    public.assert_missing(&path).await;
    private.assert_exists(&path).await;

    // A private club stays private, so its pictures stay where they are.
    app.put(format!("/clubs/{}", club.slug))
        .acting_as(&owner)
        .form([("name", "Fan art fridays"), ("visibility", "public")])
        .await
        .assert_invalid(&["visibility"]);
    public.assert_missing(&path).await;
    private.assert_exists(&path).await;
}

#[laravel::test]
async fn staff_suspend_a_club_and_hand_it_over_with_an_audit_trail(app: Application) {
    let public = storage::fake("public").unwrap();
    storage::fake("local").unwrap();
    let owner = User::factory().create().await.unwrap();
    let heir = User::factory().create().await.unwrap();
    let staff = User::factory().create().await.unwrap();
    let helper = User::factory().create().await.unwrap();
    support::grant(&staff, "moderator").await;
    support::grant(&helper, "support").await;
    let club = start(&app, &owner, "Trouble makers", "public").await;
    member(&club, &heir, "member").await;
    app.post("/posts")
        .acting_as(&owner)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "Look"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let path = picture_path(&latest_post().await).await;
    let desk = format!("/desk/clubs/{}", club.id);

    app.get("/desk/clubs").acting_as(&owner).await.assert_not_found();
    app.get(&desk).acting_as(&owner).await.assert_not_found();
    app.get("/desk/clubs").acting_as(&helper).await.assert_forbidden();
    app.post(format!("{desk}/suspension"))
        .acting_as(&helper)
        .form([("reason", "x")])
        .await
        .assert_forbidden();
    app.get("/desk/clubs")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Desk/Clubs/Index")
        .equals("clubs.0.slug", club.slug.as_str())
        .equals("clubs.0.owner", owner.handle.as_str());

    app.post(format!("{desk}/suspension"))
        .acting_as(&staff)
        .form([("reason", "Harassment in the notices")])
        .await
        .assert_redirect();
    app.get(format!("/clubs/{}", club.slug))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get("/clubs").await.assert_inertia().has_count("clubs", 0);
    public.assert_missing(&path).await;
    app.get(&desk)
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("Desk/Clubs/Show")
        .equals("club.suspension.reason", "Harassment in the notices")
        .has_count("posts", 1);

    app.delete(format!("{desk}/suspension"))
        .acting_as(&staff)
        .await
        .assert_redirect();
    app.get(format!("/clubs/{}", club.slug)).await.assert_ok();
    public.assert_exists(&path).await;

    app.post(format!("{desk}/owner"))
        .acting_as(&staff)
        .form([
            ("handle", format!("@{}", staff.handle).as_str()),
            ("reason", "Owner left"),
        ])
        .await
        .assert_invalid(&["handle"]);
    app.post(format!("{desk}/owner"))
        .acting_as(&staff)
        .form([("handle", heir.handle.as_str()), ("reason", "Owner asked us to")])
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &heir).await.as_deref(), Some("owner"));

    let club_id = club.id;
    let audited = db::query!(
        "SELECT string_agg(action, ',' ORDER BY id) FROM audit_logs WHERE subject_type = 'club' AND subject_id = {club_id}"
    )
    .scalar::<String>()
    .await
    .unwrap();
    assert_eq!(
        audited.as_deref(),
        Some("club.suspended,club.unsuspended,club.owner_transferred")
    );
}

#[laravel::test]
async fn the_app_finds_joins_and_runs_clubs(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let owner_token = app::actions::tokens::issue(&owner, "test phone").await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    app.get("/api/v1/clubs").await.assert_status(401);
    app.post("/api/v1/clubs")
        .token(&owner_token)
        .json(json!({ "name": "Isekai inn", "visibility": "private" }))
        .await
        .assert_ok()
        .assert_json_path("club.slug", "isekai-inn")
        .assert_json_path("club.private", true);

    app.get("/api/v1/clubs?q=isekai")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", "isekai-inn");
    app.post("/api/v1/clubs/isekai-inn/membership")
        .token(&token)
        .json(json!({ "message": "Hi!" }))
        .await
        .assert_ok()
        .assert_json_path("status", "requested")
        .assert_json_path("standing.requested", true);
    app.get("/api/v1/clubs/isekai-inn/requests")
        .token(&token)
        .await
        .assert_not_found();
    app.get("/api/v1/clubs/isekai-inn/requests")
        .token(&owner_token)
        .await
        .assert_ok()
        .assert_json_path("data.0.person.handle", fan.handle.as_str());
    app.post(format!("/api/v1/clubs/isekai-inn/requests/{}/approval", fan.id))
        .token(&owner_token)
        .await
        .assert_ok();
    app.get("/api/v1/me/clubs")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", "isekai-inn");

    app.post("/api/v1/posts")
        .token(&token)
        .json(json!({ "body": "Checking in", "club": "isekai-inn" }))
        .await
        .assert_ok()
        .assert_json_path("club.slug", "isekai-inn");
    app.get("/api/v1/clubs/isekai-inn/posts")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("posts.0.body", "Checking in");
    app.post("/api/v1/clubs/isekai-inn/notices")
        .token(&token)
        .json(json!({ "title": "Mine now", "body": "No" }))
        .await
        .assert_not_found();
    app.delete("/api/v1/clubs/isekai-inn/membership")
        .token(&token)
        .await
        .assert_ok();
    app.get("/api/v1/clubs/isekai-inn/posts")
        .token(&token)
        .await
        .assert_not_found();
}

/// Every club route, as `(method, path)`, with `{club}`, `{fan}` and `{notice}` to fill in.
const WEB_WRITES: [(&str, &str); 11] = [
    ("POST", "/clubs"),
    ("PUT", "/clubs/{club}"),
    ("POST", "/clubs/{club}/membership"),
    ("DELETE", "/clubs/{club}/membership"),
    ("POST", "/clubs/{club}/requests/{fan}/approval"),
    ("DELETE", "/clubs/{club}/requests/{fan}"),
    ("PUT", "/clubs/{club}/members/{fan}"),
    ("DELETE", "/clubs/{club}/members/{fan}"),
    ("POST", "/clubs/{club}/notices"),
    ("DELETE", "/clubs/{club}/notices/{notice}"),
    ("POST", "/clubs/{club}/owner"),
];

const API_ROUTES: [(&str, &str); 18] = [
    ("GET", "/api/v1/clubs"),
    ("GET", "/api/v1/me/clubs"),
    ("POST", "/api/v1/clubs"),
    ("GET", "/api/v1/clubs/{club}"),
    ("GET", "/api/v1/clubs/{club}/posts"),
    ("GET", "/api/v1/clubs/{club}/members"),
    ("PUT", "/api/v1/clubs/{club}"),
    ("POST", "/api/v1/clubs/{club}/membership"),
    ("DELETE", "/api/v1/clubs/{club}/membership"),
    ("GET", "/api/v1/clubs/{club}/requests"),
    ("POST", "/api/v1/clubs/{club}/requests/{fan}/approval"),
    ("DELETE", "/api/v1/clubs/{club}/requests/{fan}"),
    ("PUT", "/api/v1/clubs/{club}/members/{fan}"),
    ("DELETE", "/api/v1/clubs/{club}/members/{fan}"),
    ("POST", "/api/v1/clubs/{club}/notices"),
    ("DELETE", "/api/v1/clubs/{club}/notices/{notice}"),
    ("POST", "/api/v1/clubs/{club}/owner"),
    ("GET", "/api/v1/posts/{post}/pictures/1"),
];

#[laravel::test]
async fn guests_and_suspended_fans_cannot_touch_a_club(app: Application) {
    storage::fake("public").unwrap();
    storage::fake("local").unwrap();
    let owner = User::factory().create().await.unwrap();
    let suspended = User::factory().create().await.unwrap();
    let waiting = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Night owls", "private").await;
    member(&club, &suspended, "moderator").await;
    app.post(format!("/clubs/{}/membership", club.slug))
        .acting_as(&waiting)
        .form([("message", "Hi")])
        .await
        .assert_redirect();
    app.post(format!("/clubs/{}/notices", club.slug))
        .acting_as(&owner)
        .form([("title", "Rules"), ("body", "Be kind.")])
        .await
        .assert_redirect();
    app.post("/posts")
        .acting_as(&owner)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "Members only"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let (club_id, suspended_id) = (club.id, suspended.id);
    let notice = db::query!("SELECT id FROM club_notices WHERE club_id = {club_id}")
        .scalar::<i64>()
        .await
        .unwrap()
        .unwrap();
    let token = app::actions::tokens::issue(&suspended, "test phone").await.unwrap();
    // A moderator who has since been suspended: the strongest standing a suspended fan can have.
    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {suspended_id}")
        .update()
        .await
        .unwrap();
    // `acting_as` hands the handler this very struct, so load it again as the server would.
    let suspended = User::find(suspended_id).await.unwrap().unwrap();
    let fill = |path: &str| {
        path.replace("{club}", &club.slug)
            .replace("{fan}", &waiting.id.to_string())
            .replace("{notice}", &notice.to_string())
            .replace("{post}", &post.id.to_string())
    };
    let body = json!({ "name": "Taken over", "visibility": "public", "role": "moderator", "user": suspended.id,
                       "title": "Gone", "body": "Gone", "message": "" });

    let suspended_id_text = suspended.id.to_string();
    let form = vec![
        ("name", "Taken over"),
        ("visibility", "public"),
        ("role", "moderator"),
        ("user", suspended_id_text.as_str()),
        ("title", "Gone"),
        ("body", "Gone"),
    ];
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
            request.form(form.clone()).await.assert_redirect_to("/login");
        }
    }
    for path in ["/clubs/new".to_owned(), fill("/clubs/{club}/manage")] {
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
            request.json(body.clone()).await.assert_status(401);
        }
    }

    // Nothing moved: the request still waits, the notice is up, the club is as it was.
    let club = Club::find(club_id).await.unwrap().unwrap();
    assert_eq!(
        (club.name.as_str(), club.visibility.as_str(), club.members_count),
        ("Night owls", "private", 2)
    );
    assert_eq!(role_of(&club, &owner).await.as_deref(), Some("owner"));
    assert_eq!(role_of(&club, &waiting).await, None);
    let (requests, notices) = db::query!(
        "SELECT (SELECT count(*) FROM club_requests WHERE club_id = {club_id}), \
                (SELECT count(*) FROM club_notices WHERE club_id = {club_id})"
    )
    .select_one_as::<(i64, i64)>()
    .await
    .unwrap()
    .unwrap();
    assert_eq!((requests, notices), (1, 1));
    // track B: a blocked fan's attempts belong here once blocking exists.
}

#[laravel::test]
async fn a_removed_member_loses_the_thread_under_their_own_post(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let author = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Late night watch", "private").await;
    member(&club, &author, "member").await;
    app.post("/posts")
        .acting_as(&author)
        .form([("body", "Episode nine thoughts"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let post = latest_post().await;

    let (club_id, author_id) = (club.id, author.id);
    db::query!("DELETE FROM club_members WHERE club_id = {club_id} AND user_id = {author_id}")
        .statement()
        .await
        .unwrap();

    // Out of the club means out of its threads, their own post's included.
    app.get(format!("/p/{}", post.id))
        .acting_as(&author)
        .await
        .assert_not_found();
    app.post(format!("/p/{}/comments", post.id))
        .acting_as(&author)
        .form([("body", "Still here")])
        .await
        .assert_not_found();
    // They can still take their own post down.
    app.delete(format!("/p/{}", post.id))
        .acting_as(&author)
        .await
        .assert_redirect();
    assert!(Post::find(post.id).await.unwrap().is_none());
}

#[laravel::test]
async fn moderators_take_down_posts_in_their_club_and_nowhere_else(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let writer = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Isekai nights", "public").await;
    let other = start(&app, &moderator, "Slice of life", "public").await;
    member(&club, &moderator, "moderator").await;
    member(&club, &writer, "member").await;
    member(&other, &writer, "member").await;

    app.post("/posts")
        .acting_as(&writer)
        .form([("body", "Off topic"), ("club", other.slug.as_str())])
        .await
        .assert_redirect();
    let elsewhere = latest_post().await;
    app.post("/posts")
        .acting_as(&writer)
        .form([("body", "Spam link"), ("club", club.slug.as_str())])
        .await
        .assert_redirect();
    let here = latest_post().await;

    // A plain member can't, and another club's owner can't reach into this one.
    let (club_id, writer_id) = (club.id, writer.id);
    db::query!("UPDATE club_members SET role = 'member' WHERE club_id = {club_id} AND user_id = {writer_id}")
        .update()
        .await
        .unwrap();
    let bystander = User::factory().create().await.unwrap();
    member(&club, &bystander, "member").await;
    app.delete(format!("/p/{}", here.id))
        .acting_as(&bystander)
        .await
        .assert_not_found();
    app.delete(format!("/p/{}", elsewhere.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.delete(format!("/p/{}", here.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert!(Post::find(here.id).await.unwrap().is_none());
    assert!(Post::find(elsewhere.id).await.unwrap().is_some());
}

#[laravel::test]
async fn staff_cannot_act_on_a_club_run_by_someone_at_or_above_them(app: Application) {
    storage::fake("public").unwrap();
    storage::fake("local").unwrap();
    let admin = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    support::grant(&moderator, "moderator").await;
    let theirs = start(&app, &admin, "Admin's corner", "public").await;
    let mine = start(&app, &moderator, "Moderator's den", "public").await;

    app.post(format!("/desk/clubs/{}/suspension", theirs.id))
        .acting_as(&moderator)
        .form([("reason", "Testing rank")])
        .await
        .assert_forbidden();
    // Nor one they run themselves.
    app.post(format!("/desk/clubs/{}/suspension", mine.id))
        .acting_as(&moderator)
        .form([("reason", "Testing rank")])
        .await
        .assert_forbidden();

    // An admin's suspension is the admin's to lift.
    app.post(format!("/desk/clubs/{}/suspension", mine.id))
        .acting_as(&admin)
        .form([("reason", "Spam")])
        .await
        .assert_redirect();
    let other_moderator = User::factory().create().await.unwrap();
    support::grant(&other_moderator, "moderator").await;
    app.delete(format!("/desk/clubs/{}/suspension", mine.id))
        .acting_as(&other_moderator)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn a_removed_member_stays_out_for_a_while(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let troll = User::factory().create().await.unwrap();
    let club = start(&app, &owner, "Calm corner", "public").await;
    let page = format!("/clubs/{}", club.slug);
    app.post(format!("{page}/membership"))
        .acting_as(&troll)
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &troll).await.as_deref(), Some("member"));

    app.delete(format!("{page}/members/{}", troll.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(role_of(&club, &troll).await, None);
    app.post(format!("{page}/membership"))
        .acting_as(&troll)
        .await
        .assert_invalid(&["membership"]);
    assert_eq!(role_of(&club, &troll).await, None);
}
