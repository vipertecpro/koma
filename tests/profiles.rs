use app::models::User;
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn profiles_are_public_at_their_handle(app: Application) {
    let user = User::factory().create().await.unwrap();

    app.get(format!("/@{}", user.handle))
        .await
        .assert_ok()
        .assert_inertia()
        .component("profiles/Show")
        .equals("profile.handle", user.handle.as_str())
        .missing("profile.email")
        .equals("following", false);
}

#[laravel::test]
async fn banned_profiles_disappear(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user {
        banned_at: laravel::now()
    })
    .await
    .unwrap();

    app.get(format!("/@{}", user.handle)).await.assert_not_found();
}

#[laravel::test]
async fn following_moves_both_counters_and_never_double_counts(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let artist = User::factory().create().await.unwrap();
    let path = format!("/@{}/follow", artist.handle);

    app.post(&path).acting_as(&fan).await.assert_redirect();
    app.post(&path).acting_as(&fan).await.assert_redirect();

    let artist_now = User::find(artist.id).await.unwrap().unwrap();
    let fan_now = User::find(fan.id).await.unwrap().unwrap();
    assert_eq!(artist_now.followers_count, 1);
    assert_eq!(fan_now.following_count, 1);

    app.delete(&path).acting_as(&fan).await.assert_redirect();
    assert_eq!(User::find(artist.id).await.unwrap().unwrap().followers_count, 0);
}

#[laravel::test]
async fn nobody_can_follow_themselves(app: Application) {
    let fan = User::factory().create().await.unwrap();

    app.post(format!("/@{}/follow", fan.handle))
        .acting_as(&fan)
        .await
        .assert_redirect();

    assert_eq!(User::find(fan.id).await.unwrap().unwrap().followers_count, 0);
}

#[laravel::test]
async fn editing_a_profile_resizes_the_photo_and_saves_links(app: Application) {
    let disk = storage::fake("public").unwrap();
    let user = User::factory().create().await.unwrap();

    app.post("/settings/profile")
        .acting_as(&user)
        .attach("avatar", Attachment::from_path("tests/fixtures/avatar.png"))
        .form([
            ("name", "Meera Pillai"),
            ("handle", "meera.draws"),
            ("bio", "Fan art on weekends."),
            ("links", "https://example.com/portfolio\nhttps://www.example.org"),
        ])
        .await
        .assert_redirect();

    let user = User::find(user.id).await.unwrap().unwrap();
    assert_eq!(user.handle, "meera.draws");
    assert_eq!(user.links.0.len(), 2);
    assert_eq!(user.links.0[1].label, "example.org");
    let avatar = user.avatar_path.expect("an avatar was stored");
    assert!(avatar.ends_with(".jpg"));
    disk.assert_exists(&avatar).await;
}

#[laravel::test]
async fn a_picture_declaring_a_huge_size_is_refused_before_it_is_decoded(app: Application) {
    let disk = storage::fake("public").unwrap();
    let user = User::factory().create().await.unwrap();

    // 74 bytes on disk that claim to be 30,000 by 30,000 pixels: decoded, it would take 2.7 GB.
    app.post("/settings/profile")
        .acting_as(&user)
        .attach("avatar", Attachment::from_path("tests/fixtures/huge-header.png"))
        .form([("name", "Meera Pillai"), ("handle", "meera.draws")])
        .await
        .assert_invalid(&["avatar"]);

    let user = User::find(user.id).await.unwrap().unwrap();
    assert!(user.avatar_path.is_none());
    disk.assert_missing("avatars").await;
}

#[laravel::test]
async fn links_must_be_web_addresses(app: Application) {
    let user = User::factory().create().await.unwrap();

    app.post("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "A"),
            ("handle", user.handle.as_str()),
            ("links", "javascript:alert(1)"),
        ])
        .await
        .assert_invalid(&["links"]);
}
