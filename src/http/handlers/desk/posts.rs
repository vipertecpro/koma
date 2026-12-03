use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::posts;
use crate::models::{DeskPolicy, User};

#[laravel::query]
pub struct Filters {
    /// "removed" for posts staff have taken down; anything else lists live posts.
    #[default]
    state: String,
    /// An author's handle, with or without the @.
    #[default]
    #[validate(max_length(31))]
    author: String,
    before: Option<i64>,
}

/// Posts, newest first, for staff to review. Spoilers are never covered here.
pub async fn index(Authenticated(staff): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;

    let handle = filters.author.trim().trim_start_matches('@').to_lowercase();
    let author = match handle.is_empty() {
        true => None,
        false => User::query().filter(User::handle.eq(&handle)).first().await?,
    };
    let removed = filters.state == "removed";
    let feed = match (handle.is_empty(), &author) {
        (false, None) => posts::Feed {
            posts: Vec::new(),
            next: None,
        },
        _ => posts::for_desk(removed, author.as_ref().map(|author| author.id), filters.before).await?,
    };

    Ok(inertia::render(
        "Desk/Posts/Index",
        props! {
            posts => inertia::merge(feed.posts),
            older => feed.next,
            filters => serde_json::json!({ "state": if removed { "removed" } else { "live" }, "author": filters.author }),
        },
    ))
}
