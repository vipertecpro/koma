use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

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
    /// Where it was made: `JP`, `CN` (donghua) or `KR`.
    #[default]
    pub country: String,
    pub premiered_on: Option<Date>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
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
