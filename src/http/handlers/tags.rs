use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::hashtags;
use crate::actions::posts::Reader;
use crate::http::handlers::home::FeedPage;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// A tag's posts, newest first, for anyone, through the same shield as the home feed: it brings
/// strangers' posts about episodes you may not have seen. Hidden and unknown tags are both not
/// found, so the page doesn't confirm that staff hid one.
pub async fn show(
    auth: Auth<User>,
    Params(name): Params<String>,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Page> {
    let tag = match hashtags::normalise(&name) {
        Some(name) => hashtags::find(&name).await?,
        None => None,
    };
    let Some(tag) = tag else {
        return Err(laravel::abort(404));
    };
    let reader = Reader::Fan(auth.user().await?.map(|viewer| viewer.id));
    let (for_posts, before) = (tag.clone(), cursor.before);

    Ok(inertia::render(
        "Tags/Show",
        props! {
            tag,
            posts => inertia::scroll_with(async move || -> laravel::Result<FeedPage> {
                let page = hashtags::posts(&for_posts, reader, before).await?;
                Ok(FeedPage { data: page.posts, before, next: page.next })
            }),
        },
    ))
}
