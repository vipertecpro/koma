use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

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
