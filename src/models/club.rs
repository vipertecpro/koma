use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// Fans gathered around a show or a shared love. Its owner is the member whose role is `owner`
/// (see `actions::clubs`), so there is no owner column to fall out of step with the members.
#[model(route_key = "slug")]
pub struct Club {
    pub id: i64,
    pub slug: String,
    pub name: String,
    #[default]
    pub description: String,
    /// `public` or `private`. A private club's posts, notices and members are for members only.
    #[default]
    pub visibility: String,
    pub series_id: Option<i64>,
    #[default]
    pub members_count: i32,
    pub suspended_at: Option<Timestamp>,
    pub suspended_by: Option<i64>,
    pub suspension_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Club {
    pub fn is_private(&self) -> bool {
        self.visibility == "private"
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended_at.is_some()
    }
}

#[factory(Club)]
pub struct ClubFactory;

impl ClubFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Club> {
        create!(Club {
            slug: format!("{}-{}", fake.slug(), fake.alphanumeric(6).to_lowercase()),
            name: format!("{} club", fake.word()),
        })
    }
}
