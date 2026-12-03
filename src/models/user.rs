use laravel::auth::{Authenticatable, RememberToken};
use laravel::crypt::Encrypted;
use laravel::db::Json;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub email: String,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    #[default]
    pub links: Json<Vec<Link>>,
    #[default]
    pub favourite_genres: Json<Vec<String>>,
    pub avatar_path: Option<String>,
    pub cover_path: Option<String>,
    #[default]
    pub followers_count: i64,
    #[default]
    pub following_count: i64,
    pub verified_at: Option<Timestamp>,
    pub email_verified_at: Option<Timestamp>,
    /// A new address waiting for its code (`actions::verification`). Never sent to a browser or
    /// the app as part of the account; the Settings pages show it on their own.
    #[serde(skip)]
    pub pending_email: Option<String>,
    pub onboarded_at: Option<Timestamp>,
    pub last_seen_at: Option<Timestamp>,
    /// The character this fan holds dearest, their 推し.
    pub oshi_id: Option<i64>,
    pub oshi_since: Option<Timestamp>,
    #[serde(skip)]
    pub suspended_until: Option<Timestamp>,
    #[serde(skip)]
    pub banned_at: Option<Timestamp>,
    #[serde(skip)]
    pub moderation_note: Option<String>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<Encrypted<String>>,
    #[serde(skip)]
    pub two_factor_confirmed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A link on a profile, such as a portfolio or a commissions page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// Where an account stands, from the platform's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Active,
    Suspended,
    Banned,
}

impl User {
    pub fn standing(&self) -> Standing {
        if self.banned_at.is_some() {
            return Standing::Banned;
        }

        match self.suspended_until {
            Some(until) if until > laravel::now().timestamp() => Standing::Suspended,
            _ => Standing::Active,
        }
    }

    /// Verified their email and finished the welcome steps: what the website asks before any
    /// write, and what the API asks before it gives out a token.
    pub fn is_set_up(&self) -> bool {
        self.email_verified_at.is_some() && self.onboarded_at.is_some()
    }

    pub fn has_two_factor(&self) -> bool {
        self.two_factor_confirmed_at.is_some()
    }

    pub fn avatar_url(&self) -> Option<String> {
        self.avatar_path.as_ref().map(|path| format!("/storage/{path}"))
    }

    pub fn cover_url(&self) -> Option<String> {
        self.cover_path.as_ref().map(|path| format!("/storage/{path}"))
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            handle: handle_from(&fake.unique().user_name()),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            onboarded_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn not_onboarded(self) -> Self {
        self.state(|user, _| user.onboarded_at(None::<Timestamp>))
    }
}

/// Reduces a user name to the characters a handle allows: lowercase letters, digits, `_` and `.`.
pub fn handle_from(name: &str) -> String {
    let handle: String = name
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .take(30)
        .collect();

    if handle.len() < 3 {
        format!("fan_{handle}")
    } else {
        handle
    }
}
