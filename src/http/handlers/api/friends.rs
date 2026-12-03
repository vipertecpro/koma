use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::blocks::{self, Visibility};
use crate::actions::friends;
use crate::http::resources::PersonSummary;
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    #[validate(max_length(64))]
    before: Option<String>,
}

/// `GET /me/friends`: the signed-in fan's friends, 30 at a time, with how many there are.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (people, next) = friends::page(user.id, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();

    Ok(Json(
        json!({ "data": people, "next": next, "count": friends::count(user.id).await? }),
    ))
}

/// `GET /users/{handle}/friends`, as the profile's friends tab shows them.
pub async fn show(
    Authenticated(viewer): Authenticated<User>,
    user: User,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    // Track B: as the website's friends tab.
    blocks::refuse_if_hidden(Some(&viewer), &user).await?;
    let visibility = Visibility::of(Some(viewer.id)).await?;

    let (people, next) = friends::page(user.id, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people
        .iter()
        .filter(|person| !visibility.hides(person.id))
        .map(PersonSummary::from)
        .collect();

    Ok(Json(json!({ "data": people, "next": next })))
}
