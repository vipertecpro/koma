use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::hashtags::{self, Tag};
use crate::actions::posts::{PostCard, Reader};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

#[derive(Serialize)]
pub struct TagPage {
    tag: Tag,
    posts: Vec<PostCard>,
    next: Option<i64>,
}

/// A tag and a page of its posts, newest first, through the home feed's shield. Hidden and
/// unknown tags are both not found.
pub async fn show(
    Authenticated(fan): Authenticated<User>,
    Params(name): Params<String>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<TagPage>> {
    let tag = match hashtags::normalise(&name) {
        Some(name) => hashtags::find(&name).await?,
        None => None,
    };
    let Some(tag) = tag else {
        return Err(laravel::abort(404));
    };
    let page = hashtags::posts(&tag, Reader::Fan(Some(fan.id)), cursor.before).await?;

    Ok(Json(TagPage {
        tag,
        posts: page.posts,
        next: page.next,
    }))
}
