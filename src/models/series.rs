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
