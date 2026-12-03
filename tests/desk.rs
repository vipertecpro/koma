mod support;

use app::models::{AuditLog, User};
use laravel::db;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_desk_does_not_exist_for_fans(app: Application) {
    let fan = User::factory().create().await.unwrap();

    app.get("/desk").acting_as(&fan).await.assert_not_found();
    app.get("/desk/people").acting_as(&fan).await.assert_not_found();
}

#[laravel::test]
async fn support_staff_can_look_people_up_but_not_ban_them(app: Application) {
    let staff = User::factory().create().await.unwrap();
    support::grant(&staff, "support").await;
    let fan = User::factory().create().await.unwrap();

    app.get("/desk/people")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Desk/People/Index");
    app.get(format!("/desk/people/{}", fan.id))
        .acting_as(&staff)
        .await
        .assert_ok();
    app.post(format!("/desk/people/{}/ban", fan.id))
        .acting_as(&staff)
        .form([("reason", "spam")])
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn moderators_suspend_people_and_it_is_audited(app: Application) {
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let fan = User::factory().create().await.unwrap();

    app.post(format!("/desk/people/{}/suspension", fan.id))
        .acting_as(&moderator)
        .form([("days", "3"), ("reason", "Untagged spoilers, third time")])
        .await
        .assert_redirect();

    let fan = User::find(fan.id).await.unwrap().unwrap();
    assert_eq!(fan.standing(), app::models::Standing::Suspended);

    let entry = AuditLog::query().first().await.unwrap().unwrap();
    assert_eq!(entry.action, "person.suspended");
    assert_eq!(entry.actor_id, Some(moderator.id));
    assert_eq!(entry.subject_id, Some(fan.id));
}

#[laravel::test]
async fn people_search_finds_by_handle(app: Application) {
    let staff = User::factory().create().await.unwrap();
    support::grant(&staff, "support").await;
    let target = User::factory().create().await.unwrap();
    User::factory().count(5).create().await.unwrap();

    app.get(format!("/desk/people?q={}", target.handle))
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("people", 1)
        .equals("people.0.id", target.id);
}

#[laravel::test]
async fn only_role_managers_change_roles(app: Application) {
    let admin = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    let owner = User::factory().create().await.unwrap();
    support::grant(&owner, "owner").await;
    let fan = User::factory().create().await.unwrap();

    app.post("/desk/roles/3/members")
        .acting_as(&admin)
        .form([("handle", fan.handle.as_str())])
        .await
        .assert_forbidden();
    app.post("/desk/roles/3/members")
        .acting_as(&owner)
        .form([("handle", fan.handle.as_str())])
        .await
        .assert_redirect();

    app.get("/desk").acting_as(&fan).await.assert_ok();
}

#[laravel::test]
async fn staff_act_only_on_people_ranked_below_them(app: Application) {
    let moderator = User::factory().create().await.unwrap();
    support::grant(&moderator, "moderator").await;
    let other_moderator = User::factory().create().await.unwrap();
    support::grant(&other_moderator, "moderator").await;
    let admin = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;

    app.post(format!("/desk/people/{}/ban", admin.id))
        .acting_as(&moderator)
        .form([("reason", "payback")])
        .await
        .assert_forbidden();
    app.post(format!("/desk/people/{}/suspension", other_moderator.id))
        .acting_as(&moderator)
        .form([("days", "3"), ("reason", "payback")])
        .await
        .assert_forbidden();
    app.post(format!("/desk/people/{}/two-factor-reset", moderator.id))
        .acting_as(&moderator)
        .await
        .assert_forbidden();
    app.get(format!("/desk/people/{}", admin.id))
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("can_moderate", false);

    app.post(format!("/desk/people/{}/suspension", moderator.id))
        .acting_as(&admin)
        .form([("days", "1"), ("reason", "Banned a colleague")])
        .await
        .assert_redirect();
    assert_eq!(
        User::find(moderator.id).await.unwrap().unwrap().standing(),
        app::models::Standing::Suspended
    );
}

#[laravel::test]
async fn only_owners_make_owners_and_the_last_owner_stays(app: Application) {
    let owner = User::factory().create().await.unwrap();
    support::grant(&owner, "owner").await;
    let admin = User::factory().create().await.unwrap();
    support::grant(&admin, "admin").await;
    let fan = User::factory().create().await.unwrap();
    db::query!(
        "INSERT INTO role_permissions (role_id, permission) SELECT id, 'roles.manage' FROM roles WHERE slug = 'admin'"
    )
    .insert()
    .await
    .unwrap();

    // Roles 1, 2 and 3 are owner, admin and moderator.
    for role in [1, 2] {
        app.post(format!("/desk/roles/{role}/members"))
            .acting_as(&admin)
            .form([("handle", fan.handle.as_str())])
            .await
            .assert_forbidden();
    }
    app.post("/desk/roles/3/members")
        .acting_as(&admin)
        .form([("handle", fan.handle.as_str())])
        .await
        .assert_redirect();
    app.delete(format!("/desk/roles/1/members/{}", owner.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.put("/desk/roles/2")
        .acting_as(&admin)
        .form([("permissions[]", "people.view")])
        .await
        .assert_forbidden();

    app.delete(format!("/desk/roles/1/members/{}", owner.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let owners = db::query!("SELECT count(*) FROM role_user WHERE role_id = 1")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(owners, Some(1));
}

#[laravel::test]
async fn the_desk_sets_where_a_series_was_made_and_when_it_premiered(app: Application) {
    use app::models::Series;

    let editor = User::factory().create().await.unwrap();
    support::grant(&editor, "catalogue").await;
    let fan = User::factory().create().await.unwrap();
    let form = |country: &'static str, premiered_on: &'static str| {
        [
            ("title", "Scissor Seven"),
            ("format", "ona"),
            ("status", "finished"),
            ("season", "spring"),
            ("year", "2018"),
            ("spoiler_window_days", "30"),
            ("country", country),
            ("premiered_on", premiered_on),
        ]
    };

    app.post("/desk/catalogue")
        .acting_as(&editor)
        .form(form("CN", ""))
        .await
        .assert_redirect();
    let series = Series::first_where(Series::slug.eq("scissor-seven"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(series.country, "CN");
    // Left empty, the premiere is the first day of its season.
    assert_eq!(
        series.premiered_on.map(|date| date.to_string()).as_deref(),
        Some("2018-04-01")
    );

    // The form sends that guess back; correcting the year moves it, as no one chose it.
    let mut corrected = form("CN", "2018-04-01");
    corrected[4] = ("year", "2019");
    app.put("/desk/catalogue/scissor-seven")
        .acting_as(&editor)
        .form(corrected)
        .await
        .assert_redirect();
    let series = Series::find(series.id).await.unwrap().unwrap();
    assert_eq!(
        series.premiered_on.map(|date| date.to_string()).as_deref(),
        Some("2019-04-01")
    );

    app.put("/desk/catalogue/scissor-seven")
        .acting_as(&editor)
        .form(form("CN", "2018-04-20"))
        .await
        .assert_redirect();
    let series = Series::find(series.id).await.unwrap().unwrap();
    assert_eq!(
        series.premiered_on.map(|date| date.to_string()).as_deref(),
        Some("2018-04-20")
    );

    let audit = AuditLog::query()
        .filter(AuditLog::action.eq("series.updated"))
        .order_by(AuditLog::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(audit.details["country"], "CN");
    assert_eq!(audit.details["premiered_on"], "2018-04-20");
    assert_eq!(audit.details["was"]["premiered_on"], "2019-04-01");

    // A typo far in the future would pin the series to the top of Newest.
    app.put("/desk/catalogue/scissor-seven")
        .acting_as(&editor)
        .form(form("CN", "2205-04-20"))
        .await
        .assert_invalid(&["premiered_on"]);

    app.put("/desk/catalogue/scissor-seven")
        .acting_as(&editor)
        .form(form("TW", "2018-02-30"))
        .await
        .assert_invalid(&["country", "premiered_on"]);
    app.put("/desk/catalogue/scissor-seven")
        .acting_as(&fan)
        .form(form("JP", ""))
        .await
        .assert_not_found();
    assert_eq!(Series::find(series.id).await.unwrap().unwrap().country, "CN");
}
