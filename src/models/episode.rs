use laravel::model::model;
use laravel::time::Timestamp;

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
