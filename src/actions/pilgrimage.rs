//! 聖地巡礼, anime pilgrimage: fans travel to the real places a story is set in. Each place keeps
//! a count of the fans who have stamped it, like the stamp books at the stations in Japan.
//!
//! Koma never learns where a fan is. The app works out the distance on the phone, and a stamp
//! records only which place and when.

use laravel::db;
use serde::Serialize;

use crate::models::{Place, User};

#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct PlaceLine {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub stamps_count: i32,
    pub stamped: bool,
}

/// The places a series is set in, in the order Wikidata lists them, and whether `user` has
/// stamped each one.
pub async fn places(series_id: i64, user: Option<&User>) -> laravel::Result<Vec<PlaceLine>> {
    let user_id = user.map_or(0, |user| user.id);

    db::query!(
        "SELECT p.id, p.name, p.name_native, p.latitude, p.longitude, p.stamps_count, \
                EXISTS (SELECT 1 FROM place_stamps s WHERE s.place_id = p.id AND s.user_id = {user_id}) AS stamped \
         FROM place_series ps JOIN places p ON p.id = ps.place_id \
         WHERE ps.series_id = {series_id} ORDER BY ps.position LIMIT 24"
    )
    .select_as::<PlaceLine>()
    .await
}

/// Stamps the place in the fan's book. Returns false if it was already stamped.
pub async fn stamp(user: &User, place: &Place) -> laravel::Result<bool> {
    let (user_id, place_id) = (user.id, place.id);

    db::transaction(async |_| {
        let inserted = db::query!(
            "INSERT INTO place_stamps (user_id, place_id, stamped_on) VALUES ({user_id}, {place_id}, current_date) \
             ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?
        .rows_affected()
            == 1;
        if inserted {
            db::query!("UPDATE places SET stamps_count = stamps_count + 1 WHERE id = {place_id}")
                .update()
                .await?;
        }

        Ok(inserted)
    })
    .await
}

/// Takes the stamp out of the fan's book. Returns false if there wasn't one.
pub async fn unstamp(user: &User, place: &Place) -> laravel::Result<bool> {
    let (user_id, place_id) = (user.id, place.id);

    db::transaction(async |_| {
        let removed = db::query!("DELETE FROM place_stamps WHERE user_id = {user_id} AND place_id = {place_id}")
            .delete()
            .await?
            == 1;
        if removed {
            db::query!("UPDATE places SET stamps_count = stamps_count - 1 WHERE id = {place_id}")
                .update()
                .await?;
        }

        Ok(removed)
    })
    .await
}

/// How many places the fan has stamped.
pub async fn stamps(user_id: i64) -> laravel::Result<i64> {
    Ok(
        db::query!("SELECT count(*) FROM place_stamps WHERE user_id = {user_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}
