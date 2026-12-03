mod support;

use app::actions::birthdays;
use app::models::{Character, Place, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;
use support::{cast_in, series_with_episodes};

/// Noon on 7 December 2027 in Japan.
fn japan_noon() -> Timestamp {
    "2027-12-07T03:00:00Z".parse().unwrap()
}

async fn born_on(character: &Character, month: i16, day: i16) {
    let id = character.id;
    db::query!("UPDATE characters SET birth_month = {month}, birth_day = {day} WHERE id = {id}")
        .update()
        .await
        .unwrap();
}

async fn oshi_count(character: &Character) -> i32 {
    let id = character.id;
    db::query!("SELECT oshi_count FROM characters WHERE id = {id}")
        .scalar::<i32>()
        .await
        .unwrap()
        .unwrap()
}

async fn oshi_of(user: &User) -> Option<i64> {
    let id = user.id;
    db::query!("SELECT oshi_id FROM users WHERE id = {id}")
        .scalar::<Option<i64>>()
        .await
        .unwrap()
        .flatten()
}

#[laravel::test]
async fn a_fan_has_one_oshi_at_a_time_and_the_counts_stay_exact(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(1, Some(30)).await;
    let first = cast_in(&[&series], 0).await;
    let second = cast_in(&[&series], 1).await;

    app.put(format!("/characters/{}/oshi", first.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    app.put(format!("/characters/{}/oshi", first.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    assert_eq!(oshi_of(&fan).await, Some(first.id));
    assert_eq!(oshi_count(&first).await, 1);

    app.put(format!("/characters/{}/oshi", second.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    assert_eq!(oshi_count(&first).await, 0);
    assert_eq!(oshi_count(&second).await, 1);

    let fan = User::query()
        .filter(User::id.eq(fan.id))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get(format!("/characters/{}", second.slug))
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("bonds.is_oshi", true)
        .equals("bonds.oshi_count", 1);

    app.delete(format!("/characters/{}/oshi", second.slug))
        .acting_as(&fan)
        .await
        .assert_redirect();
    assert_eq!(oshi_of(&fan).await, None);
    assert_eq!(oshi_count(&second).await, 0);
}

#[laravel::test]
async fn choosing_an_oshi_needs_an_account(app: Application) {
    let series = series_with_episodes(1, Some(30)).await;
    let character = cast_in(&[&series], 0).await;

    app.put(format!("/characters/{}/oshi", character.slug))
        .await
        .assert_redirect_to("/login");
    assert_eq!(oshi_count(&character).await, 0);
}

#[laravel::test]
async fn birthdays_are_kept_in_japan_time_and_wished_once_a_year(app: Application) {
    app.travel_to(japan_noon());
    let fan = User::factory().create().await.unwrap();
    let series = series_with_episodes(1, Some(30)).await;
    let birthday = cast_in(&[&series], 0).await;
    let tomorrow = cast_in(&[&series], 1).await;
    born_on(&birthday, 12, 7).await;
    born_on(&tomorrow, 12, 8).await;

    app.get(format!("/characters/{}", birthday.slug))
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("bonds.birthday.label", "7 December")
        .equals("bonds.birthday.today", true)
        .equals("bonds.wishes.count", 0)
        .equals("bonds.wishes.mine", false);

    let wish = format!("/characters/{}/wishes", birthday.slug);
    app.post(&wish).acting_as(&fan).await.assert_redirect();
    app.post(&wish).acting_as(&fan).await.assert_redirect();
    app.get(format!("/characters/{}", birthday.slug))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("bonds.wishes.count", 1)
        .equals("bonds.wishes.mine", true);

    app.post(format!("/characters/{}/wishes", tomorrow.slug))
        .acting_as(&fan)
        .await
        .assert_status(422);
    app.get(format!("/characters/{}", tomorrow.slug))
        .acting_as(&fan)
        .await
        .assert_inertia()
        .equals("bonds.birthday.days_until", 1)
        .equals("bonds.wishes", serde_json::Value::Null);

    app.get("/home")
        .acting_as(&fan)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("born_today", 1)
        .equals("born_today.0.slug", birthday.slug.as_str())
        .equals("born_today.0.series.slug", series.slug.as_str());
}

#[test]
fn a_leap_day_birthday_is_kept_on_the_28th_in_other_years() {
    let until = |today| birthdays::days_until_birthday(2, 29, today);
    assert_eq!(until(date(2027, 2, 28)), Some(0));
    assert_eq!(until(date(2028, 2, 28)), Some(1));
    assert_eq!(until(date(2028, 2, 29)), Some(0));
    assert_eq!(until(date(2027, 3, 1)), Some(365));
    assert_eq!(birthdays::days_until_birthday(12, 7, date(2027, 12, 8)), Some(365));
}

#[laravel::test]
async fn the_app_home_has_the_fans_oshi_and_todays_birthdays(app: Application) {
    app.travel_to(japan_noon());
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = series_with_episodes(1, Some(30)).await;
    let character = cast_in(&[&series], 0).await;
    born_on(&character, 12, 7).await;

    app.put(format!("/api/v1/characters/{}/oshi", character.slug))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("character.slug", character.slug.as_str())
        .assert_json_path("bonds.birthday.month", 12)
        .assert_json_path("bonds.is_oshi", true)
        .assert_json_path("bonds.oshi_count", 1);
    app.post(format!("/api/v1/characters/{}/wishes", character.slug))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("bonds.wishes.count", 1);

    app.get("/api/v1/discover")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("oshi.character.slug", character.slug.as_str())
        .assert_json_path("oshi.birthday.today", true)
        .assert_json_path("oshi.wished", true)
        .assert_json_path("born_today.0.slug", character.slug.as_str());
}

#[laravel::test]
async fn a_pilgrim_stamps_a_place_once_and_koma_never_hears_where_they_are(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = series_with_episodes(1, Some(30)).await;
    let place = create!(Place {
        name: "Suga Shrine",
        name_native: Some("須賀神社".to_owned()),
        latitude: 35.6857,
        longitude: 139.7224,
    })
    .await
    .unwrap();
    let (series_id, place_id) = (series.id, place.id);
    db::query!("INSERT INTO place_series (series_id, place_id, position) VALUES ({series_id}, {place_id}, 0)")
        .insert()
        .await
        .unwrap();

    let stamp = format!("/api/v1/places/{}/stamps", place.id);
    app.post(&stamp)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("stamps_count", 1);
    app.post(&stamp)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("stamps_count", 1);

    app.get(format!("/api/v1/series/{}", series.slug))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("places.0.name", "Suga Shrine")
        .assert_json_path("places.0.stamped", true);
    app.get(format!("/series/{}", series.slug))
        .await
        .assert_inertia()
        .equals("places.0.stamped", false)
        .equals("places.0.stamps_count", 1);

    // Only the day is kept, never the time: a stamp mustn't say where a fan was to the second.
    let kept: Vec<String> = db::query!("SELECT stamped_on::text FROM place_stamps")
        .select()
        .await
        .unwrap()
        .iter()
        .map(|row| row.try_get::<String>(0).unwrap())
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].len(), "2026-12-03".len());

    // A fan can take a stamp back out, and the count follows, once.
    app.delete(&stamp)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("stamped", false)
        .assert_json_path("stamps_count", 0);
    app.delete(&stamp)
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("stamps_count", 0);
}

#[laravel::test]
async fn a_fan_card_carries_a_qr_code_to_the_profile(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    let series = series_with_episodes(1, Some(30)).await;
    let character = cast_in(&[&series], 0).await;
    app::actions::oshi::choose(&fan, &character).await.unwrap();

    app.get(format!("/@{}/card", fan.handle))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profiles/Card")
        .equals("card.oshi.slug", character.slug.as_str())
        .equals("card.number", format!("No. {:06}", fan.id).as_str());

    app.get("/api/v1/me/card")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("card.profile.handle", fan.handle.as_str())
        .assert_json_path("card.oshi.series.slug", series.slug.as_str())
        .assert_see("<svg")
        .assert_see(&format!("/@{}", fan.handle));
}

#[laravel::test]
async fn the_app_hears_when_the_next_episode_of_an_airing_series_is_expected(app: Application) {
    let fan = User::factory().create().await.unwrap();
    let token = app::actions::tokens::issue(&fan, "test phone").await.unwrap();
    // Episodes 1 to 4 aired two days ago (the helper dates them all alike); 12 in the run.
    let airing = series_with_episodes(4, Some(2)).await;
    let (airing_id, fan_id) = (airing.id, fan.id);
    db::query!("UPDATE series SET status = 'airing', episodes_count = 12 WHERE id = {airing_id}")
        .update()
        .await
        .unwrap();
    let finished = series_with_episodes(4, Some(2)).await;
    let finished_id = finished.id;
    db::query!(
        "INSERT INTO watchlist_entries (user_id, series_id, status, progress, created_at, updated_at) \
         VALUES ({fan_id}, {airing_id}, 'watching', 3, now(), now()), \
                ({fan_id}, {finished_id}, 'watching', 3, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    let in_five_days = laravel::now().timestamp().as_second() + 5 * 24 * 60 * 60;
    app.get("/api/v1/me/upcoming")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("upcoming", 1)
        .assert_json_path("upcoming.0.series.slug", airing.slug.as_str())
        .assert_json_path("upcoming.0.number", 5)
        .assert_json_path_where("upcoming.0.expected_at", |at: i64| (at - in_five_days).abs() < 60);
}
