use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::friends;
use crate::http::resources::PersonSummary;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    #[validate(max_length(64))]
    before: Option<String>,
}

/// `/friends`: the people you follow who follow you back, and people you might want to follow.
/// "Older" appends the next page of friends; suggestions only load with the page.
pub async fn index(Authenticated(user): Authenticated<User>, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let (people, next) = friends::page(user.id, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();
    let user_id = user.id;

    Ok(inertia::render(
        "Friends/Index",
        props! {
            friends => inertia::merge(people),
            next,
            count => friends::count(user.id).await?,
            suggestions => inertia::defer(async move || friends::suggestions(user_id, 12).await),
        },
    ))
}
