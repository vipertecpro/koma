use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// A screening, meetup or cosplay gathering. Who may see it, and its address, is decided in
/// `actions::events`.
#[model]
pub struct Event {
    pub id: i64,
    pub user_id: i64,
    pub club_id: Option<i64>,
    pub page_id: Option<i64>,
    pub title: String,
    #[default]
    pub description: String,
    /// `screening`, `meetup`, `cosplay` or `other`.
    pub kind: String,
    pub online: bool,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// The host's IANA time zone, such as `Asia/Tokyo`.
    pub time_zone: String,
    pub city: Option<String>,
    pub venue: Option<String>,
    pub address: Option<String>,
    pub link: Option<String>,
    #[default]
    pub where_for_going: bool,
    pub capacity: Option<i32>,
    #[default]
    pub going_count: i32,
    #[default]
    pub interested_count: i32,
    pub cancelled_at: Option<Timestamp>,
    pub suspended_at: Option<Timestamp>,
    pub suspended_by: Option<i64>,
    pub suspension_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Event {
    pub fn is_suspended(&self) -> bool {
        self.suspended_at.is_some()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled_at.is_some()
    }

    pub fn has_ended(&self) -> bool {
        self.ends_at <= laravel::now().timestamp()
    }
}

#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        let starts_at = laravel::now().timestamp() + laravel::time::SignedDuration::from_hours(48);
        create!(Event {
            user_id: 1,
            title: format!("{} watch party", fake.word()),
            kind: "screening".to_owned(),
            online: true,
            starts_at: starts_at,
            ends_at: starts_at + laravel::time::SignedDuration::from_hours(2),
            time_zone: "Asia/Tokyo".to_owned(),
        })
    }
}
