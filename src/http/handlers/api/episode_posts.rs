use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::posts::{self, Feed, Reader};
use crate::models::{Series, User};

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

pub async fn index(
    Authenticated(viewer): Authenticated<User>,
    series: Series,
    Params((_, number)): Params<(String, i32)>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Feed>> {
    Ok(Json(
        posts::about_episode(series.id, number, Reader::Fan(Some(viewer.id)), cursor.before).await?,
    ))
}
