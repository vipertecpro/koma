use laravel::db;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::actions::{oshi, pilgrimage, two_factor};
use crate::http::handlers::characters::spotlights;
use crate::http::resources::{CharacterSpotlight, Profile};
use crate::models::{Standing, User};

/// A fan's card: who they are, their 推し, what they've watched and where they've been, and a QR
/// code to their profile, so fans who meet at a convention can follow each other by scanning.
#[derive(Clone, Debug, Serialize)]
pub struct FanCard {
    pub profile: Profile,
    pub oshi: Option<CharacterSpotlight>,
    /// The fan's number, from the order they joined: "No. 000042".
    pub number: String,
    pub url: String,
    pub qr: String,
    pub watching: i64,
    pub completed: i64,
    pub stamps: i64,
}

pub async fn show(user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    Ok(inertia::render("profiles/Card", props! { card => card(&user).await? }))
}

pub async fn card(user: &User) -> laravel::Result<FanCard> {
    let user_id = user.id;
    let row = db::query!(
        "SELECT count(*) FILTER (WHERE status = 'watching'), count(*) FILTER (WHERE status = 'completed') \
         FROM watchlist_entries WHERE user_id = {user_id}"
    )
    .select_one()
    .await?;
    let (watching, completed) = match row {
        Some(row) => (row.try_get::<i64>(0)?, row.try_get::<i64>(1)?),
        None => (0, 0),
    };
    let oshi = match oshi::of(user).await? {
        Some(character) => spotlights(&[character]).await?.into_iter().next(),
        None => None,
    };
    let url = laravel::url::to(&format!("/@{}", user.handle));

    Ok(FanCard {
        profile: Profile::from(user),
        oshi,
        number: format!("No. {:06}", user.id),
        qr: two_factor::qr_svg(&url)?,
        url,
        watching,
        completed,
        stamps: pilgrimage::stamps(user.id).await?,
    })
}
