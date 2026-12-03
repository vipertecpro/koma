use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::blocks::{self, Visibility};
use crate::actions::follows::{self, Direction};
use crate::http::resources::PersonSummary;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

pub async fn index(
    Authenticated(me): Authenticated<User>,
    user: User,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<serde_json::Value>> {
    blocks::refuse_if_hidden(Some(&me), &user).await?;
    let visibility = Visibility::of(Some(me.id)).await?;
    let (people, next) = follows::page(user.id, Direction::Followers, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people
        .iter()
        .filter(|person| !visibility.hides(person.id))
        .map(PersonSummary::from)
        .collect();

    Ok(Json(json!({ "data": people, "next": next })))
}
