//! The shapes Koma sends to pages and API clients. Models never go out whole, so a new column
//! can't leak into a response by accident.

use serde::{Deserialize, Serialize};

use crate::models::{Link, Standing, User};
use crate::support::artwork;

/// What everyone may see about a person.
#[derive(Clone, Debug, Serialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub links: Vec<Link>,
    pub favourite_genres: Vec<String>,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub followers_count: i64,
    pub following_count: i64,
    pub verified: bool,
    pub joined: String,
}

impl From<&User> for Profile {
    fn from(user: &User) -> Self {
        Profile {
            id: user.id,
            name: user.name.clone(),
            handle: user.handle.clone(),
            bio: user.bio.clone(),
            pronouns: user.pronouns.clone(),
            links: user.links.0.clone(),
            favourite_genres: user.favourite_genres.0.clone(),
            avatar_url: user.avatar_url(),
            cover_url: user.cover_url(),
            followers_count: user.followers_count,
            following_count: user.following_count,
            verified: user.verified_at.is_some(),
            joined: user.created_at.strftime("%B %Y").to_string(),
        }
    }
}

/// A one-line person, for lists such as followers.
#[derive(Clone, Debug, Serialize)]
pub struct PersonSummary {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub verified: bool,
    pub bio: Option<String>,
}

impl From<&User> for PersonSummary {
    fn from(user: &User) -> Self {
        PersonSummary {
            id: user.id,
            name: user.name.clone(),
            handle: user.handle.clone(),
            avatar_url: user.avatar_url(),
            verified: user.verified_at.is_some(),
            bio: user.bio.clone(),
        }
    }
}

/// The signed-in person, as every page sees them.
#[derive(Clone, Debug, Serialize)]
pub struct Me {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub email: String,
    pub avatar_url: Option<String>,
    pub verified_email: bool,
    pub two_factor: bool,
    pub is_staff: bool,
    pub standing: Standing,
}

impl Me {
    pub fn new(user: &User, is_staff: bool) -> Self {
        Me {
            id: user.id,
            name: user.name.clone(),
            handle: user.handle.clone(),
            email: user.email.clone(),
            avatar_url: user.avatar_url(),
            verified_email: user.email_verified_at.is_some(),
            two_factor: user.has_two_factor(),
            is_staff,
            standing: user.standing(),
        }
    }
}

use crate::models::{Character, Episode, Series};

/// A series as cards and lists show it.
// Track A: Deserialize, so /explore can keep cards in the cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeriesCard {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub title_native: Option<String>,
    pub format: String,
    pub status: String,
    pub season: Option<String>,
    pub year: Option<i32>,
    pub studio: Option<String>,
    pub genres: Vec<String>,
    pub episodes_count: i32,
    pub watchers_count: i64,
    pub title_romaji: Option<String>,
    pub cover_url: Option<String>,
    pub theme_colour: Option<String>,
    pub score: Option<f64>,
    pub country: String,
}

impl From<&Series> for SeriesCard {
    fn from(series: &Series) -> Self {
        SeriesCard {
            id: series.id,
            slug: series.slug.clone(),
            title: series.title.clone(),
            title_native: series.title_native.clone(),
            format: series.format.clone(),
            status: series.status.clone(),
            season: series.season.clone(),
            year: series.year,
            studio: series.studio.clone(),
            genres: series.genres.0.clone(),
            episodes_count: series.episodes_count,
            watchers_count: series.watchers_count,
            title_romaji: series.title_romaji.clone().filter(|romaji| romaji != &series.title),
            cover_url: artwork::url(&series.cover_url),
            theme_colour: series.theme_colour.clone(),
            score: series.score,
            country: series.country.clone(),
        }
    }
}

/// A character in a cast list or rail.
// Track A: Deserialize, so /explore can keep cards in the cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterCard {
    pub slug: String,
    pub name: String,
    pub name_native: Option<String>,
    pub kind: Option<String>,
    pub image_url: Option<String>,
}

impl From<&Character> for CharacterCard {
    fn from(character: &Character) -> Self {
        CharacterCard {
            slug: character.slug.clone(),
            name: character.name.clone(),
            name_native: character.name_native.clone(),
            kind: character.kind.clone(),
            image_url: artwork::url(&character.image_url),
        }
    }
}

/// Everything a character's page shows. The biography is Wikipedia's (CC BY-SA), so its link
/// always travels with it.
#[derive(Clone, Debug, Serialize)]
pub struct CharacterDetail {
    pub slug: String,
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
    pub wikidata_url: Option<String>,
    pub series_count: i32,
}

impl From<&Character> for CharacterDetail {
    fn from(character: &Character) -> Self {
        CharacterDetail {
            slug: character.slug.clone(),
            name: character.name.clone(),
            name_native: character.name_native.clone(),
            summary: character.summary.clone(),
            biography: character.biography.clone(),
            biography_url: character.biography_url.clone(),
            gender: character.gender.clone(),
            kind: character.kind.clone(),
            affiliation: character.affiliation.clone(),
            voices: character.voices.0.clone(),
            image_url: artwork::url(&character.image_url),
            wikidata_url: character
                .wikidata_id
                .as_ref()
                .map(|id| format!("https://www.wikidata.org/wiki/{id}")),
            series_count: character.series_count,
        }
    }
}

/// The series a character is best known from, which gives them their colour wherever they go.
#[derive(Clone, Debug, Serialize)]
pub struct SeriesBrief {
    pub slug: String,
    pub title: String,
    pub title_native: Option<String>,
    pub theme_colour: Option<String>,
    pub cover_url: Option<String>,
}

impl From<&Series> for SeriesBrief {
    fn from(series: &Series) -> Self {
        SeriesBrief {
            slug: series.slug.clone(),
            title: series.title.clone(),
            title_native: series.title_native.clone(),
            theme_colour: series.theme_colour.clone(),
            cover_url: artwork::url(&series.cover_url),
        }
    }
}

/// A character away from their series' page (a birthday, a fan's 推し), with their series.
#[derive(Clone, Debug, Serialize)]
pub struct CharacterSpotlight {
    #[serde(flatten)]
    pub card: CharacterCard,
    pub series: Option<SeriesBrief>,
    /// "7 December".
    pub birthday: Option<String>,
    pub oshi_count: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct EpisodeLine {
    pub number: i32,
    pub title: String,
    pub aired: Option<String>,
    pub duration_minutes: i32,
}

impl From<&Episode> for EpisodeLine {
    fn from(episode: &Episode) -> Self {
        EpisodeLine {
            number: episode.number,
            title: episode.title.clone(),
            aired: episode.aired_at.map(|at| at.strftime("%-d %b %Y").to_string()),
            duration_minutes: episode.duration_minutes,
        }
    }
}
