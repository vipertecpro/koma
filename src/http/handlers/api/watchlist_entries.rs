use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::watchlist::{self, Status};
use crate::models::{Series, User};

#[laravel::input]
#[validate(authenticated)]
pub struct EntryInput {
    #[validate(required)]
    status: String,
    #[serde(default)]
    progress: i32,
    #[validate(min_value(1), max_value(10))]
    score: Option<i16>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Valid(input): Valid<EntryInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(status) = Status::parse(&input.status) else {
        invalid!(status => "Choose watching, completed, planned, paused or dropped.");
    };
    let entry = watchlist::save(&user, &series, status, input.progress, input.score).await?;

    Ok(Json(json!({ "entry": entry })))
}
