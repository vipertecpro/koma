use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::saved_posts;
use crate::http::handlers::home::FeedPage;
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// The fan's saved posts, newest saved first. The address names nobody, so there is no one
/// else's list to ask for.
pub async fn index(Authenticated(fan): Authenticated<User>, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let before = cursor.before;

    Ok(inertia::render(
        "Saved",
        props! {
            saved => inertia::scroll_with(async move || -> laravel::Result<FeedPage> {
                let page = saved_posts::page(&fan, before).await?;
                Ok(FeedPage { data: page.posts, before, next: page.next })
            }),
        },
    ))
}
