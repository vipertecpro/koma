use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model(route_key = "slug")]
pub struct Series {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub title_native: Option<String>,
    pub synopsis: Option<String>,
    #[default]
    pub format: String,
    #[default]
    pub status: String,
    pub season: Option<String>,
    pub year: Option<i32>,
    pub studio: Option<String>,
    #[default]
    pub genres: Json<Vec<String>>,
    #[default]
    pub episodes_count: i32,
    #[default]
    pub spoiler_window_days: i32,
    #[default]
    pub watchers_count: i64,
    pub title_romaji: Option<String>,
    pub mal_id: Option<i32>,
    pub wikidata_id: Option<String>,
    pub cover_url: Option<String>,
    pub theme_colour: Option<String>,
    pub score: Option<f64>,
    #[default]
    pub tags: Json<Vec<String>>,
    pub synopsis_url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Episode {
    pub id: i64,
    pub series_id: i64,
    pub number: i32,
    pub title: String,
    pub aired_at: Option<Timestamp>,
    #[default]
    pub duration_minutes: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(route_key = "slug")]
pub struct Character {
    pub id: i64,
    pub slug: String,
    pub wikidata_id: Option<String>,
    pub name: String,
    pub name_native: Option<String>,
    pub summary: Option<String>,
    pub biography: Option<String>,
    pub biography_url: Option<String>,
    pub gender: Option<String>,
    pub kind: Option<String>,
    pub affiliation: Option<String>,
    #[default]
    pub voices: Json<Vec<String>>,
    pub image_url: Option<String>,
    #[default]
    pub series_count: i32,
    pub birth_month: Option<i16>,
    pub birth_day: Option<i16>,
    /// How many fans have this character as their 推し; changed with users.oshi_id.
    #[default]
    pub oshi_count: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A real place a story is set in, from Wikidata's "narrative location".
#[model]
pub struct Place {
    pub id: i64,
    pub wikidata_id: Option<String>,
    pub name: String,
    pub name_native: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    #[default]
    pub stamps_count: i32,
}

#[factory(Character)]
pub struct CharacterFactory;

impl CharacterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Character> {
        create!(Character {
            slug: fake.unique().slug(),
            name: fake.name(),
        })
    }
}

#[factory(Series)]
pub struct SeriesFactory;

impl SeriesFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Series> {
        create!(Series {
            slug: fake.unique().slug(),
            title: fake.words(3),
            format: "tv",
            status: "finished",
            spoiler_window_days: 30,
        })
    }
}
