//! The real anime catalogue, built by `koma:catalogue` from openly licensed sources:
//!
//! - anime-offline-database (ODbL 1.0 / DbCL 1.0), started by manami-project and continued by
//!   cedya77: titles, format, status, season, episodes, studios, tags, the cross-site score and
//!   the poster URL.
//! - Wikidata (CC0): English and Japanese titles, how widely each series is documented (which
//!   decides which 3,000 make the cut), the characters with their names, details and birthdays,
//!   and the real places each story is set in.
//! - Wikipedia (CC BY-SA 4.0): the synopsis and character biographies, always shown with a link
//!   back to the article and its licence.
//!
//! The fetched data lives in `storage/catalogue`, which git ignores: the repository carries the
//! importer, never the data. Artwork stays a URL; nothing is downloaded and kept.

use serde::{Deserialize, Serialize};

pub mod colour;
pub mod import;
mod sources;

pub const DIR: &str = "storage/catalogue";
pub const FILE: &str = "storage/catalogue/catalogue.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalogue {
    pub release: String,
    pub series: Vec<SeriesRecord>,
    pub characters: Vec<CharacterRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesRecord {
    pub mal_id: i64,
    pub wikidata_id: Option<String>,
    pub title: String,
    pub title_romaji: String,
    pub title_native: Option<String>,
    /// `JP`, `CN` or `KR`. Catalogues built before Browse don't have it, and load as Japan.
    #[serde(default = "japan")]
    pub country: String,
    pub synopsis: Option<String>,
    pub synopsis_url: Option<String>,
    pub format: String,
    pub status: String,
    pub season: Option<String>,
    pub year: Option<i32>,
    pub episodes: i32,
    pub duration_minutes: i32,
    pub studio: Option<String>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub score: Option<f64>,
    pub cover_url: Option<String>,
    pub theme_colour: Option<String>,
    /// Wikidata ids of the series' characters, best known first.
    pub characters: Vec<String>,
    /// Real places the story is set in.
    #[serde(default)]
    pub places: Vec<PlaceRecord>,
}

fn japan() -> String {
    "JP".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceRecord {
    pub wikidata_id: String,
    pub name: String,
    pub name_native: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterRecord {
    pub wikidata_id: String,
    pub name: String,
    pub name_native: Option<String>,
    pub summary: Option<String>,
    pub biography: Option<String>,
    pub biography_url: Option<String>,
    pub gender: Option<String>,
    pub kind: Option<String>,
    pub affiliation: Option<String>,
    pub voices: Vec<String>,
    pub image_url: Option<String>,
    /// Month and day.
    #[serde(default)]
    pub birthday: Option<(u8, u8)>,
}

/// The built catalogue, when `koma:catalogue` has been run on this machine.
pub fn load() -> Option<Catalogue> {
    let bytes = std::fs::read(FILE).ok()?;
    serde_json::from_slice(&bytes).ok()
}
