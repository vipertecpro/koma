//! The shapes Koma sends to pages and API clients. Models never go out whole, so a new column
//! can't leak into a response by accident.

use serde::Serialize;

use crate::models::{Link, Standing, User};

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
