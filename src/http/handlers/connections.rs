use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::follows::{self, Direction};
use crate::http::resources::{PersonSummary, Profile};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

pub async fn followers(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    list(user, Direction::Followers, cursor).await
}

pub async fn following(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    list(user, Direction::Following, cursor).await
}

async fn list(user: User, direction: Direction, cursor: Cursor) -> laravel::Result<Page> {
    let (people, next) = follows::page(user.id, direction, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();

    Ok(inertia::render(
        "profiles/Connections",
        props! {
            profile => Profile::from(&user),
            direction => match direction {
                Direction::Followers => "followers",
                Direction::Following => "following",
            },
            people,
            next,
        },
    ))
}
