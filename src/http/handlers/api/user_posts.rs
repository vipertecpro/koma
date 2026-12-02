use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::posts::{self, Feed, Reader};
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

pub async fn index(
    Authenticated(viewer): Authenticated<User>,
    user: User,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Feed>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    Ok(Json(
        posts::by_author(user.id, Reader::Fan(Some(viewer.id)), cursor.before).await?,
    ))
}
