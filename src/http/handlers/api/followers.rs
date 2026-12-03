use laravel::prelude::*;
use serde_json::json;

use crate::actions::follows::{self, Direction};
use crate::http::resources::PersonSummary;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

pub async fn index(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Json<serde_json::Value>> {
    let (people, next) = follows::page(user.id, Direction::Followers, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();

    Ok(Json(json!({ "data": people, "next": next })))
}
