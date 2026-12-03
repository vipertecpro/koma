//! Track C (community): pages for studios, creators and fan groups, their managers, the
//! verification badge and staff suspensions. `tests/pages.rs` is the landing page's.

mod support;

use app::models::{Page, Post, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

/// Makes a page through the website, as a fan would.
async fn make(app: &Application, owner: &User, name: &str, kind: &str) -> Page {
    app.post("/pages")
        .acting_as(owner)
        .form([("name", name), ("kind", kind), ("about", "Hello from us.")])
        .await
        .assert_redirect();
    Page::query()
        .order_by(Page::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a page was made")
}

async fn add_manager(app: &Application, page: &Page, owner: &User, fan: &User) {
    app.post(format!("/pages/{}/managers", page.slug))
        .acting_as(owner)
        .form([("handle", fan.handle.as_str())])
        .await
        .assert_redirect();
}

async fn role_of(page: &Page, fan: &User) -> Option<String> {
    let (page_id, user_id) = (page.id, fan.id);
    db::query!("SELECT role FROM page_managers WHERE page_id = {page_id} AND user_id = {user_id}")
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

async fn audited(page: &Page) -> Option<String> {
    let page_id = page.id;
    db::query!(
        "SELECT string_agg(action, ',' ORDER BY id) FROM audit_logs WHERE subject_type = 'page' AND subject_id = {page_id}"
    )
    .scalar::<String>()
    .await
    .unwrap()
}

#[laravel::test]
async fn a_fan_makes_a_page_and_posts_speak_as_it(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();

    app.post("/pages")
        .form([("name", "Studio Kumo"), ("kind", "studio")])
        .await
        .assert_redirect_to("/login");
    for (field, form) in [
        ("name", [("name", "K"), ("kind", "studio"), ("website", "")]),
        ("kind", [("name", "Studio Kumo"), ("kind", "label"), ("website", "")]),
        (
            "website",
            [
                ("name", "Studio Kumo"),
                ("kind", "studio"),
                ("website", "http://kumo.example"),
            ],
        ),
        (
            "website",
            [
                ("name", "Studio Kumo"),
                ("kind", "studio"),
                ("website", "javascript:alert(1)"),
            ],
        ),
    ] {
        // A fresh fan each time, so the starts limit doesn't step in first.
        let trying = User::factory().create().await.unwrap();
        app.post("/pages")
            .acting_as(&trying)
            .form(form)
            .await
            .assert_invalid(&[field]);
    }

    let page = make(&app, &owner, "  Studio   Kumo\u{200B} ", "studio").await;
    assert_eq!((page.slug.as_str(), page.name.as_str()), ("studio-kumo", "Studio Kumo"));
    assert_eq!(role_of(&page, &owner).await.as_deref(), Some("owner"));
    let again = make(&app, &outsider, "Studio Kumo", "fan_group").await;
    assert_eq!(again.slug, "studio-kumo-2");
    let native = make(&app, &outsider, "雲スタジオ", "creator").await;
    // Other scripts get a readable Latin address, and the name stays as written.
    let rtl = make(&app, &outsider, "استوديو الغيم", "creator").await;
    for made in [&native, &rtl] {
        assert!(
            !made.slug.is_empty()
                && made
                    .slug
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}",
            made.slug
        );
    }
    assert_eq!(
        (native.name.as_str(), rtl.name.as_str()),
        ("雲スタジオ", "استوديو الغيم")
    );

    // Only a manager posts as the page, and a post goes in a club or on a page, not both.
    app.post("/posts")
        .acting_as(&outsider)
        .form([("body", "Hijack"), ("page", page.slug.as_str())])
        .await
        .assert_invalid(&["page"]);
    app.post("/clubs")
        .acting_as(&owner)
        .form([("name", "Kumo fans"), ("visibility", "public")])
        .await
        .assert_redirect();
    app.post("/posts")
        .acting_as(&owner)
        .form([("body", "Both"), ("page", page.slug.as_str()), ("club", "kumo-fans")])
        .await
        .assert_invalid(&["page"]);
    app.post("/posts")
        .acting_as(&owner)
        .form([("body", "Our first trailer is out"), ("page", page.slug.as_str())])
        .await
        .assert_redirect_to(format!("/pages/{}", page.slug));
    let post = latest_post().await;

    // Everyone else sees the page as the author; who wrote it stays private.
    for viewer in [None, Some(&outsider)] {
        for path in [format!("/pages/{}", page.slug), format!("/p/{}", post.id)] {
            let request = app.get(&path);
            let request = match viewer {
                Some(viewer) => request.acting_as(viewer),
                None => request,
            };
            let response = request.await;
            response.assert_ok();
            assert!(!response.text().contains(&owner.handle), "{path} names the manager");
        }
    }
    app.get(format!("/pages/{}", page.slug))
        .await
        .assert_inertia()
        .component("Pages/Show")
        .equals("posts.0.author.name", "Studio Kumo")
        .equals("posts.0.author.handle", "")
        .equals("posts.0.page.slug", page.slug.as_str())
        .equals("standing.role", serde_json::Value::Null);
    // Page posts stay out of the manager's profile.
    app.get(format!("/@{}", owner.handle))
        .await
        .assert_inertia()
        .has_count("posts", 0);
    // The author still sees it was them.
    app.get(format!("/p/{}", post.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("post.author.handle", owner.handle.as_str());

    let token = app::actions::tokens::issue(&outsider, "test phone").await.unwrap();
    let feed = app
        .get(format!("/api/v1/pages/{}/posts", page.slug))
        .token(&token)
        .await;
    feed.assert_ok()
        .assert_json_path("posts.0.author.name", "Studio Kumo")
        .assert_json_path("posts.0.author.handle", "");
    assert!(!feed.text().contains(&owner.handle));
    app.get(format!("/api/v1/users/{}/posts", owner.handle))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("posts", 0);
}

#[laravel::test]
async fn the_owner_picks_managers_and_managers_only_post(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let manager = User::factory().create().await.unwrap();
    let outsider = User::factory().create().await.unwrap();
    let page = make(&app, &owner, "Ink and Ash", "creator").await;
    let base = format!("/pages/{}", page.slug);

    // Strangers don't learn who runs it.
    app.get(format!("{base}/manage"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("{base}/managers"))
        .acting_as(&outsider)
        .form([("handle", outsider.handle.as_str())])
        .await
        .assert_not_found();
    app.delete(format!("{base}/managers/{}", owner.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.post(format!("{base}/managers"))
        .acting_as(&owner)
        .form([("handle", "nobody-here")])
        .await
        .assert_invalid(&["handle"]);
    app.post(format!("{base}/managers"))
        .acting_as(&owner)
        .form([("handle", format!("@{}", manager.handle.to_uppercase()).as_str())])
        .await
        .assert_redirect();
    assert_eq!(role_of(&page, &manager).await.as_deref(), Some("manager"));
    // Adding them twice is harmless.
    add_manager(&app, &page, &owner, &manager).await;

    // A manager sees the team and posts, but doesn't run the page.
    app.get(format!("{base}/manage"))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Manage")
        .equals("standing.role", "manager")
        .has_count("managers", 2);
    app.put(&base)
        .acting_as(&manager)
        .form([("name", "Mine now"), ("kind", "creator")])
        .await
        .assert_forbidden();
    app.post(format!("{base}/managers"))
        .acting_as(&manager)
        .form([("handle", outsider.handle.as_str())])
        .await
        .assert_forbidden();
    app.delete(format!("{base}/managers/{}", owner.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.post(format!("{base}/owner"))
        .acting_as(&manager)
        .form([("user", manager.id.to_string().as_str())])
        .await
        .assert_forbidden();
    app.post(format!("{base}/verification"))
        .acting_as(&manager)
        .form([("evidence", "Trust me")])
        .await
        .assert_forbidden();
    app.post("/posts")
        .acting_as(&manager)
        .form([("body", "From the team"), ("page", page.slug.as_str())])
        .await
        .assert_redirect();

    // The owner can't remove themselves, and hands over only to a manager.
    app.delete(format!("{base}/managers/{}", owner.id))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post(format!("{base}/owner"))
        .acting_as(&owner)
        .form([("user", outsider.id.to_string().as_str())])
        .await
        .assert_not_found();
    app.post(format!("{base}/owner"))
        .acting_as(&owner)
        .form([("user", manager.id.to_string().as_str())])
        .await
        .assert_redirect();
    assert_eq!(role_of(&page, &manager).await.as_deref(), Some("owner"));
    assert_eq!(role_of(&page, &owner).await.as_deref(), Some("manager"));

    // The old owner steps down and is back to a stranger.
    app.delete(format!("{base}/managers/{}", owner.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&base);
    assert_eq!(role_of(&page, &owner).await, None);
    app.get(format!("{base}/manage"))
        .acting_as(&owner)
        .await
        .assert_not_found();

    // A full team takes nobody else; the add is one statement, so two at once cannot both slip in.
    for _ in 0..12 {
        User::factory().create().await.unwrap();
    }
    let page_id = page.id;
    db::query!(
        "INSERT INTO page_managers (page_id, user_id, role) \
         SELECT {page_id}, id, 'manager' FROM users WHERE id NOT IN (SELECT user_id FROM page_managers WHERE page_id = {page_id}) \
         ORDER BY id LIMIT 20"
    )
    .statement()
    .await
    .unwrap();
    db::query!(
        "DELETE FROM page_managers WHERE page_id = {page_id} AND role = 'manager' AND user_id NOT IN \
         (SELECT user_id FROM page_managers WHERE page_id = {page_id} AND role = 'manager' ORDER BY user_id LIMIT 9)"
    )
    .delete()
    .await
    .unwrap();
    let newcomer = User::factory().create().await.unwrap();
    app.post(format!("{base}/managers"))
        .acting_as(&manager)
        .form([("handle", newcomer.handle.as_str())])
        .await
        .assert_invalid(&["handle"]);
    assert_eq!(role_of(&page, &newcomer).await, None);
}

#[laravel::test]
async fn following_counts_stay_exact(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let page = make(&app, &owner, "Cel Shaded", "fan_group").await;
    let follow = format!("/pages/{}/follow", page.slug);

    app.post(&follow).await.assert_redirect_to("/login");
    for _ in 0..2 {
        app.post(&follow).acting_as(&fan).await.assert_redirect();
    }
    assert_eq!(Page::find(page.id).await.unwrap().unwrap().followers_count, 1);
    app.get(format!("/pages/{}", page.slug))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("standing.following", true)
        .equals("page.followers_count", 1);
    for _ in 0..2 {
        app.delete(&follow).acting_as(&fan).await.assert_redirect();
    }
    assert_eq!(Page::find(page.id).await.unwrap().unwrap().followers_count, 0);

    // The list, by kind and name, most-followed first, with the fan's own pages apart.
    app.post(&follow).acting_as(&fan).await.assert_redirect();
    let quiet = make(&app, &owner, "Quiet Corner", "creator").await;
    app.get("/pages")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Pages/Index")
        .equals("pages.0.slug", page.slug.as_str())
        .equals("pages.1.slug", quiet.slug.as_str())
        .has_count("mine", 2);
    app.get("/pages?kind=creator")
        .await
        .assert_inertia()
        .has_count("pages", 1)
        .equals("pages.0.slug", quiet.slug.as_str());
    app.get("/pages?q=cel").await.assert_inertia().has_count("pages", 1);
    // A cursor that points nowhere is just the end of the list.
    app.get("/pages?before=nonsense").await.assert_ok();
    app.get("/pages?before=0:0")
        .await
        .assert_inertia()
        .has_count("pages", 0);
}

#[laravel::test]
async fn verification_is_asked_for_reviewed_and_audited(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let admin = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    let helper = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    support::grant(&moderator, "moderator").await;
    support::grant(&helper, "support").await;
    let page = make(&app, &owner, "Studio Hoshi", "studio").await;
    let base = format!("/pages/{}", page.slug);
    let desk = format!("/desk/pages/{}", page.id);

    app.post(format!("{base}/verification"))
        .acting_as(&owner)
        .form([(
            "evidence",
            "Our official account links here: https://hoshi.example/koma",
        )])
        .await
        .assert_redirect();
    // One request waits at a time.
    app.post(format!("{base}/verification"))
        .acting_as(&owner)
        .form([("evidence", "Again")])
        .await
        .assert_invalid(&["evidence"]);

    // Fans don't know the Desk exists; staff without either permission are turned away.
    app.get("/desk/pages").acting_as(&owner).await.assert_not_found();
    app.get(&desk).acting_as(&owner).await.assert_not_found();
    app.get("/desk/pages").acting_as(&helper).await.assert_forbidden();
    app.post(format!("{desk}/verification"))
        .acting_as(&moderator)
        .form([("decision", "approve")])
        .await
        .assert_forbidden();
    app.get("/desk/pages?state=waiting")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Desk/Pages/Index")
        .equals("pages.0.slug", page.slug.as_str())
        .equals("pages.0.waiting", true)
        .equals("pages.0.owner", owner.handle.as_str());
    app.get(&desk)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Desk/Pages/Show")
        .equals("can_verify", true)
        .equals("can_moderate", true)
        .equals("verifications.0.status", "pending");

    app.post(format!("{desk}/verification"))
        .acting_as(&admin)
        .form([("decision", "approve"), ("note", "Checked the link.")])
        .await
        .assert_redirect();
    // Answering twice changes nothing.
    app.post(format!("{desk}/verification"))
        .acting_as(&admin)
        .form([("decision", "decline")])
        .await
        .assert_redirect();
    assert!(Page::find(page.id).await.unwrap().unwrap().is_verified());
    app.get("/pages")
        .await
        .assert_inertia()
        .equals("pages.0.verified", true);

    app.delete(format!("{desk}/verification"))
        .acting_as(&admin)
        .form([("reason", "Turned out to be a fan account")])
        .await
        .assert_redirect();
    assert!(!Page::find(page.id).await.unwrap().unwrap().is_verified());
    app.post(format!("{base}/verification"))
        .acting_as(&owner)
        .form([("evidence", "Here is a better link")])
        .await
        .assert_redirect();
    app.post(format!("{desk}/verification"))
        .acting_as(&admin)
        .form([("decision", "decline"), ("note", "We couldn't confirm it.")])
        .await
        .assert_redirect();
    app.get(format!("{base}/manage"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("verifications.0.status", "declined")
        .equals("verifications.0.note", "We couldn't confirm it.");

    assert_eq!(
        audited(&page).await.as_deref(),
        Some("page.verified,page.unverified,page.verification_declined")
    );
}

#[laravel::test]
async fn renaming_a_verified_page_takes_the_badge_off(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let page = make(&app, &owner, "Real Studio", "studio").await;
    let page_id = page.id;
    db::query!("UPDATE pages SET verified_at = now() WHERE id = {page_id}")
        .update()
        .await
        .unwrap();
    let base = format!("/pages/{}", page.slug);
    app.post(format!("{base}/verification"))
        .acting_as(&owner)
        .form([("evidence", "Already have it")])
        .await
        .assert_invalid(&["evidence"]);

    // The about text and website can change freely.
    app.put(&base)
        .acting_as(&owner)
        .form([
            ("name", "Real Studio"),
            ("kind", "studio"),
            ("about", "New season soon. 新作アニメ制作中。"),
            ("website", "https://real.example"),
        ])
        .await
        .assert_redirect();
    let page = Page::find(page_id).await.unwrap().unwrap();
    assert!(page.is_verified());
    assert_eq!(page.website.as_deref(), Some("https://real.example"));

    app.put(&base)
        .acting_as(&owner)
        .form([("name", "Totally Real Studio"), ("kind", "studio")])
        .await
        .assert_redirect();
    let page = Page::find(page_id).await.unwrap().unwrap();
    assert!(!page.is_verified());
    // The address stays put so links keep working.
    assert_eq!(page.slug, "real-studio");
}

#[laravel::test]
async fn a_suspended_page_and_its_posts_vanish_everywhere(app: Application) {
    let public = storage::fake("public").unwrap();
    storage::fake("local").unwrap();
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let page = make(&app, &owner, "Bootleg Hub", "fan_group").await;
    app.post("/posts")
        .acting_as(&owner)
        .attach("photos[]", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([("body", "Free episodes here"), ("page", page.slug.as_str())])
        .await
        .assert_redirect();
    let post = latest_post().await;
    let path = picture_path(&post).await;
    public.assert_exists(&path).await;
    app.post(format!("/pages/{}/follow", page.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    let desk = format!("/desk/pages/{}", page.id);

    app.get(&desk)
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("can_verify", false)
        .equals("can_moderate", true);
    app.post(format!("{desk}/suspension"))
        .acting_as(&moderator)
        .form([("reason", "Links to pirated streams")])
        .await
        .assert_redirect();
    public.assert_missing(&path).await;

    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let owner_token = app::actions::tokens::issue(&owner, "test phone").await.unwrap();
    for viewer in [None, Some(&fan), Some(&owner)] {
        for path in [format!("/pages/{}", page.slug), format!("/pages/{}/manage", page.slug)] {
            let request = app.get(&path);
            let request = match viewer {
                Some(viewer) => request.acting_as(viewer),
                None => request,
            };
            let response = request.await;
            if viewer.is_none() && path.ends_with("/manage") {
                response.assert_redirect_to("/login");
            } else {
                response.assert_not_found();
            }
        }
    }
    app.get(format!("/p/{}", post.id))
        .acting_as(&fan)
        .await
        .assert_not_found();
    app.get(format!("/p/{}/pictures/0", post.id))
        .acting_as(&fan)
        .await
        .assert_not_found();
    app.post("/posts")
        .acting_as(&owner)
        .form([("body", "Still here"), ("page", page.slug.as_str())])
        .await
        .assert_invalid(&["page"]);
    app.get("/pages").await.assert_inertia().has_count("pages", 0);
    for path in [
        format!("/api/v1/pages/{}", page.slug),
        format!("/api/v1/pages/{}/posts", page.slug),
        format!("/api/v1/posts/{}", post.id),
    ] {
        app.get(&path).token(&token).await.assert_not_found();
    }
    app.get(format!("/api/v1/pages/{}/managers", page.slug))
        .token(&owner_token)
        .await
        .assert_not_found();
    app.get(&desk)
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("page.suspension.reason", "Links to pirated streams")
        .has_count("posts", 1);

    app.delete(format!("{desk}/suspension"))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    public.assert_exists(&path).await;
    app.get(format!("/pages/{}", page.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("posts", 1);
    assert_eq!(audited(&page).await.as_deref(), Some("page.suspended,page.unsuspended"));
}

#[laravel::test]
async fn the_app_finds_follows_and_runs_pages(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let owner_token = app::actions::tokens::issue(&owner, "test phone").await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();

    app.post("/api/v1/pages")
        .token(&owner_token)
        .json(json!({ "name": "Moonlit Cosplay", "kind": "creator", "website": "https://moon.example" }))
        .await
        .assert_ok()
        .assert_json_path("page.slug", "moonlit-cosplay")
        .assert_json_path("page.verified", false);
    app.get("/api/v1/me/pages")
        .token(&owner_token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", "moonlit-cosplay");
    app.get("/api/v1/pages?q=moon&kind=creator")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", "moonlit-cosplay");
    app.get("/api/v1/pages/moonlit-cosplay")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("standing.role", serde_json::Value::Null);
    app.put("/api/v1/pages/moonlit-cosplay/follow")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("following", true)
        .assert_json_path("followers_count", 1);
    app.delete("/api/v1/pages/moonlit-cosplay/follow")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("followers_count", 0);

    // Managers are for managers.
    app.get("/api/v1/pages/moonlit-cosplay/managers")
        .token(&token)
        .await
        .assert_not_found();
    app.post("/api/v1/pages/moonlit-cosplay/managers")
        .token(&owner_token)
        .json(json!({ "handle": fan.handle }))
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);
    app.put("/api/v1/pages/moonlit-cosplay")
        .token(&token)
        .json(json!({ "name": "Taken", "kind": "creator" }))
        .await
        .assert_forbidden();
    app.post("/api/v1/posts")
        .token(&token)
        .json(json!({ "body": "Shoot this Saturday", "page": "moonlit-cosplay" }))
        .await
        .assert_ok()
        .assert_json_path("page.slug", "moonlit-cosplay");
    app.post("/api/v1/pages/moonlit-cosplay/verification")
        .token(&owner_token)
        .json(json!({ "evidence": "See https://moon.example/about" }))
        .await
        .assert_ok()
        .assert_json_path("verifications.0.status", "pending");
    app.put("/api/v1/pages/moonlit-cosplay")
        .token(&owner_token)
        .json(json!({ "name": "Moonlit Cosplay Club", "kind": "fan_group" }))
        .await
        .assert_ok()
        .assert_json_path("page.name", "Moonlit Cosplay Club")
        .assert_json_path("unverified", false)
        .assert_json_path("request_withdrawn", true);
    // A new name needs checking from scratch, so the waiting request went with the old one.
    app.get("/api/v1/pages/moonlit-cosplay/managers")
        .token(&owner_token)
        .await
        .assert_ok()
        .assert_json_count_at("verifications", 0);
    app.delete(format!("/api/v1/pages/moonlit-cosplay/managers/{}", fan.id))
        .token(&token)
        .await
        .assert_ok();
    app.post("/api/v1/pages/moonlit-cosplay/owner")
        .token(&owner_token)
        .json(json!({ "user": fan.id }))
        .await
        .assert_not_found();
}

/// Every page route that changes something, as `(method, path)`, with `{page}` and `{fan}` filled in.
const WEB_WRITES: [(&str, &str); 9] = [
    ("POST", "/pages"),
    ("PUT", "/pages/{page}"),
    ("POST", "/pages/{page}/follow"),
    ("DELETE", "/pages/{page}/follow"),
    ("POST", "/pages/{page}/managers"),
    ("DELETE", "/pages/{page}/managers/{fan}"),
    ("POST", "/pages/{page}/owner"),
    ("POST", "/pages/{page}/verification"),
    ("POST", "/posts"),
];

const API_ROUTES: [(&str, &str); 14] = [
    ("GET", "/api/v1/pages"),
    ("GET", "/api/v1/me/pages"),
    ("POST", "/api/v1/pages"),
    ("GET", "/api/v1/pages/{page}"),
    ("GET", "/api/v1/pages/{page}/posts"),
    ("PUT", "/api/v1/pages/{page}"),
    ("PUT", "/api/v1/pages/{page}/follow"),
    ("DELETE", "/api/v1/pages/{page}/follow"),
    ("GET", "/api/v1/pages/{page}/managers"),
    ("POST", "/api/v1/pages/{page}/managers"),
    ("DELETE", "/api/v1/pages/{page}/managers/{fan}"),
    ("POST", "/api/v1/pages/{page}/owner"),
    ("POST", "/api/v1/pages/{page}/verification"),
    ("POST", "/api/v1/posts"),
];

#[laravel::test]
async fn guests_and_suspended_fans_cannot_touch_a_page(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let suspended = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let page = make(&app, &owner, "Night Shift", "fan_group").await;
    add_manager(&app, &page, &owner, &fan).await;
    let page_id = page.id;
    // A suspended owner: the strongest standing a suspended fan can have.
    let (suspended_id, owner_id) = (suspended.id, owner.id);
    db::query!("UPDATE page_managers SET user_id = {suspended_id} WHERE page_id = {page_id} AND user_id = {owner_id}")
        .update()
        .await
        .unwrap();
    let token = app::actions::tokens::issue(&suspended, "test phone").await.unwrap();
    db::query!("UPDATE users SET suspended_until = now() + interval '3 days' WHERE id = {suspended_id}")
        .update()
        .await
        .unwrap();
    // `acting_as` hands the handler this very struct, so load it again as the server would.
    let suspended = User::find(suspended_id).await.unwrap().unwrap();
    let fill = |path: &str| path.replace("{page}", &page.slug).replace("{fan}", &fan.id.to_string());
    let fan_id = fan.id.to_string();
    let form = vec![
        ("name", "Taken over"),
        ("kind", "studio"),
        ("handle", "someone"),
        ("user", fan_id.as_str()),
        ("evidence", "Me"),
        ("body", "Gone"),
        ("page", page.slug.as_str()),
    ];
    let body = json!({ "name": "Taken over", "kind": "studio", "handle": "someone", "user": fan.id,
                       "evidence": "Me", "body": "Gone", "page": page.slug });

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
    for path in ["/pages/new".to_owned(), fill("/pages/{page}/manage")] {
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
    // track B: a blocked fan's attempts go here once blocking exists

    // Nothing moved.
    let page = Page::find(page_id).await.unwrap().unwrap();
    assert_eq!(
        (page.name.as_str(), page.kind.as_str(), page.followers_count),
        ("Night Shift", "fan_group", 0)
    );
    assert_eq!(role_of(&page, &suspended).await.as_deref(), Some("owner"));
    assert_eq!(role_of(&page, &fan).await.as_deref(), Some("manager"));
    let (posts, requests) = db::query!(
        "SELECT (SELECT count(*) FROM posts WHERE page_id = {page_id}), \
                (SELECT count(*) FROM page_verifications WHERE page_id = {page_id})"
    )
    .select_one_as::<(i64, i64)>()
    .await
    .unwrap()
    .unwrap();
    assert_eq!((posts, requests), (0, 0));
}

#[laravel::test]
async fn handing_over_a_verified_page_takes_the_badge_off(app: Application) {
    let owner = User::factory().create().await.unwrap();
    let buyer = User::factory().create().await.unwrap();
    let page = make(&app, &owner, "Trusted Studio", "studio").await;
    let page_id = page.id;
    db::query!("UPDATE pages SET verified_at = now() WHERE id = {page_id}")
        .update()
        .await
        .unwrap();
    add_manager(&app, &page, &owner, &buyer).await;
    app.post(format!("/pages/{}/owner", page.slug))
        .acting_as(&owner)
        .form([("user", buyer.id.to_string().as_str())])
        .await
        .assert_redirect();
    let verified = db::query!("SELECT verified_at IS NOT NULL FROM pages WHERE id = {page_id}")
        .scalar::<bool>()
        .await
        .unwrap();
    assert_eq!(verified, Some(false));
}
