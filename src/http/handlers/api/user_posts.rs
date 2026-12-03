use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::blocks;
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
    if viewer.id != user.id {
        let relation = blocks::relation(viewer.id, user.id).await?;
        if relation.blocked_by {
            return Err(laravel::abort(404));
        }
        if relation.blocking {
            return Ok(Json(Feed {
                posts: Vec::new(),
                next: None,
            }));
        }
    }

    Ok(Json(
        posts::by_author(user.id, Reader::Fan(Some(viewer.id)), cursor.before).await?,
    ))
}
