use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::friends;
use crate::http::resources::{PersonSummary, Profile};
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    #[validate(max_length(64))]
    before: Option<String>,
}

/// `/@handle/friends`, beside followers and following. Both of those lists are public, so the
/// people on both are too.
pub async fn index(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    let (people, next) = friends::page(user.id, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();

    Ok(inertia::render(
        "Profiles/Connections",
        props! {
            profile => Profile::from(&user),
            direction => "friends",
            friends_count => friends::count(user.id).await?,
            people,
            next,
        },
    ))
}
