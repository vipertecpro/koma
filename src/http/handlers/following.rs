use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::blocks::{self, Visibility};
use crate::actions::follows::{self, Direction};
use crate::http::resources::{PersonSummary, Profile};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

pub async fn index(auth: Auth<User>, user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let viewer = auth.user().await?;
    blocks::refuse_if_hidden(viewer.as_ref(), &user).await?;
    let visibility = Visibility::of(viewer.map(|viewer| viewer.id)).await?;
    let (people, next) = follows::page(user.id, Direction::Following, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people
        .iter()
        .filter(|person| !visibility.hides(person.id))
        .map(PersonSummary::from)
        .collect();

    Ok(inertia::render(
        "Profiles/Connections",
        props! {
            profile => Profile::from(&user),
            direction => "following",
            people,
            next,
        },
    ))
}
