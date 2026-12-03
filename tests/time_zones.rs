//! The `timestamp` columns hold UTC without a zone, written from the app's clock. A comparison
//! with the database's own `now()` (or `to_timestamp`) has to read that clock in UTC too, or the
//! session's time zone shifts it: a token near its end looked expired, and the second page of
//! followers repeated the first, wherever the database ran ahead of UTC.

mod support;

use app::actions::follows::{self, Direction};
use app::actions::tokens;
use app::models::User;
use laravel::db;
use laravel::testing::prelude::*;

/// SQLx opens connections in UTC, so the shift only shows on a session someone set to another
/// zone (a pooler, or a connection's own `SET TIME ZONE`). The test sets one ahead of UTC.
async fn ahead_of_utc() {
    db::query!("SET TIME ZONE 'Asia/Kolkata'").statement().await.unwrap();
    let zone = db::query!("SHOW TimeZone").scalar::<String>().await.unwrap();
    assert_eq!(
        zone.as_deref(),
        Some("Asia/Kolkata"),
        "the test's queries share one session"
    );
}

#[laravel::test]
async fn a_token_lasts_until_its_utc_end_whatever_the_sessions_zone(app: Application) {
    ahead_of_utc().await;
    let fan = User::factory().create().await.unwrap();
    let token = tokens::issue(&fan, "phone").await.unwrap();
    let user_id = fan.id;

    db::query!(
        "UPDATE api_tokens SET expires_at = (now() AT TIME ZONE 'UTC') + interval '1 hour' WHERE user_id = {user_id}"
    )
    .update()
    .await
    .unwrap();
    app.get("/api/v1/me").token(&token).await.assert_ok();

    let drift = db::query!(
        "SELECT count(*) FROM api_tokens WHERE user_id = {user_id} \
         AND abs(extract(epoch FROM last_used_at - (now() AT TIME ZONE 'UTC'))) < 60 \
         AND expires_at > (now() AT TIME ZONE 'UTC') + interval '89 days'"
    )
    .scalar::<i64>()
    .await
    .unwrap();
    assert_eq!(
        drift,
        Some(1),
        "use is stamped in UTC and stretches the token by 90 days from now"
    );

    db::query!(
        "UPDATE api_tokens SET expires_at = (now() AT TIME ZONE 'UTC') - interval '1 minute' WHERE user_id = {user_id}"
    )
    .update()
    .await
    .unwrap();
    app.get("/api/v1/me").token(&token).await.assert_unauthorized();
}

#[laravel::test]
async fn the_next_page_of_followers_starts_after_the_last_one_shown(_app: Application) {
    ahead_of_utc().await;
    let star = User::factory().create().await.unwrap();
    let older = User::factory().create().await.unwrap();
    let newer = User::factory().create().await.unwrap();
    follows::follow(&older, &star).await.unwrap();
    follows::follow(&newer, &star).await.unwrap();

    let (star_id, older_id) = (star.id, older.id);
    db::query!(
        "UPDATE follows SET created_at = (now() AT TIME ZONE 'UTC') - interval '1 minute' \
         WHERE followee_id = {star_id} AND follower_id = {older_id}"
    )
    .update()
    .await
    .unwrap();

    let (first, next) = follows::page(star.id, Direction::Followers, None, 1).await.unwrap();
    assert_eq!(first.iter().map(|fan| fan.id).collect::<Vec<_>>(), [newer.id]);
    let (second, last) = follows::page(star.id, Direction::Followers, next.as_deref(), 1)
        .await
        .unwrap();
    assert_eq!(second.iter().map(|fan| fan.id).collect::<Vec<_>>(), [older.id]);
    assert!(last.is_none());
}
