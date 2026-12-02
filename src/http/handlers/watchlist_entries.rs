use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::watchlist::{self, Status};
use crate::models::{Series, User};

#[laravel::input]
#[validate(authenticated)]
pub struct EntryForm {
    #[validate(required)]
    status: String,
    #[serde(default)]
    #[validate(min_value(0), max_value(10000))]
    progress: i32,
    #[validate(min_value(1), max_value(10))]
    score: Option<i16>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    let Some(status) = Status::parse(&form.status) else {
        invalid!(status => "Choose watching, completed, planned, paused or dropped.");
    };

    watchlist::save(&user, &series, status, form.progress, form.score).await?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, series: Series) -> laravel::Result<Redirect> {
    watchlist::remove(&user, &series).await?;

    Ok(Redirect::back())
}
