//! The small cards that open over a series or character link (docs/15): enough to decide whether
//! to follow the link, nothing that needs the page. Public, like the pages they preview; the
//! viewer's own watchlist state and 推し are added when someone is signed in.

use laravel::db;
use serde::Serialize;

use crate::http::resources::{CharacterCard, SeriesCard};
use crate::models::{Character, Series, User};

/// A series' preview.
#[derive(Clone, Debug, Serialize)]
pub struct SeriesPreview {
    pub series: SeriesCard,
    /// The first few of the catalogue's tags ("Isekai", "Found family").
    pub tags: Vec<String>,
    /// The viewer's watchlist status, or `None` when it isn't on their list or nobody signed in.
    pub watchlist: Option<String>,
}

/// A character's preview.
#[derive(Clone, Debug, Serialize)]
pub struct CharacterPreview {
    pub character: CharacterCard,
    /// The most-watched series they appear in.
    pub series: Option<SeriesLink>,
    /// Month and day, or `None` when unknown.
    pub birthday: Option<[i16; 2]>,
    /// How many fans hold them as their 推し.
    pub fans: i32,
    /// Whether they're the viewer's 推し.
    pub mine: bool,
}

#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct SeriesLink {
    pub slug: String,
    pub title: String,
}

pub async fn series(series: &Series, viewer: Option<&User>) -> laravel::Result<SeriesPreview> {
    let watchlist = match viewer {
        Some(viewer) => {
            let (user_id, series_id) = (viewer.id, series.id);
            db::query!("SELECT status FROM watchlist_entries WHERE user_id = {user_id} AND series_id = {series_id}")
                .scalar::<String>()
                .await?
        }
        None => None,
    };

    Ok(SeriesPreview {
        series: SeriesCard::from(series),
        tags: series.tags.0.iter().take(4).cloned().collect(),
        watchlist,
    })
}

pub async fn character(character: &Character, viewer: Option<&User>) -> laravel::Result<CharacterPreview> {
    let character_id = character.id;
    let home = db::query!(
        "SELECT s.slug, s.title FROM character_series cs JOIN series s ON s.id = cs.series_id \
         WHERE cs.character_id = {character_id} ORDER BY s.watchers_count DESC, s.id LIMIT 1"
    )
    .select_one_as::<SeriesLink>()
    .await?;

    Ok(CharacterPreview {
        character: CharacterCard::from(character),
        series: home,
        birthday: character
            .birth_month
            .zip(character.birth_day)
            .map(|(month, day)| [month, day]),
        fans: character.oshi_count,
        mine: viewer.is_some_and(|viewer| viewer.oshi_id == Some(character.id)),
    })
}
