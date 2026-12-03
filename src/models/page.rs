use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// A studio, a creator or a fan group speaking as itself. Its owner is the manager whose role is
/// `owner` (see `actions::pages`).
#[model(route_key = "slug")]
pub struct Page {
    pub id: i64,
    pub slug: String,
    pub name: String,
    /// `studio`, `creator` or `fan_group`.
    pub kind: String,
    #[default]
    pub about: String,
    pub website: Option<String>,
    #[default]
    pub followers_count: i32,
    pub verified_at: Option<Timestamp>,
    pub verified_by: Option<i64>,
    pub suspended_at: Option<Timestamp>,
    pub suspended_by: Option<i64>,
    pub suspension_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Page {
    pub fn is_verified(&self) -> bool {
        self.verified_at.is_some()
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended_at.is_some()
    }
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page {
            slug: format!("{}-{}", fake.slug(), fake.alphanumeric(6).to_lowercase()),
            name: format!("{} studio", fake.word()),
            kind: "studio".to_owned(),
        })
    }
}
