use laravel::prelude::*;
use serde_json::json;

use crate::actions::follows::{self, Direction};
use crate::http::resources::PersonSummary;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<String>,
}

pub async fn followers(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Json<serde_json::Value>> {
    list(user, Direction::Followers, cursor).await
}

pub async fn following(user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Json<serde_json::Value>> {
    list(user, Direction::Following, cursor).await
}

async fn list(user: User, direction: Direction, cursor: Cursor) -> laravel::Result<Json<serde_json::Value>> {
    let (people, next) = follows::page(user.id, direction, cursor.before.as_deref(), 30).await?;
    let people: Vec<PersonSummary> = people.iter().map(PersonSummary::from).collect();

    Ok(Json(json!({ "data": people, "next": next })))
}
