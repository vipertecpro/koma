use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::hashtags;
use crate::models::{DeskPolicy, User};

#[laravel::query]
pub struct Filters {
    /// The start of a tag, with or without the #.
    #[default]
    #[validate(max_length(51))]
    q: String,
    /// "hidden" for tags staff have hidden; anything else lists every tag.
    #[default]
    state: String,
    before: Option<i64>,
}

/// Every hashtag, newest first, with how many live posts use it, for staff to find and hide
/// abusive ones.
pub async fn index(Authenticated(staff): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::moderate_tags, ()).await?;

    let prefix = filters.q.trim().trim_start_matches(['#', '＃']).to_lowercase();
    let hidden = filters.state == "hidden";
    let page = hashtags::for_desk(&prefix, hidden, filters.before).await?;

    Ok(inertia::render(
        "Desk/Tags/Index",
        props! {
            tags => inertia::merge(page.tags),
            older => page.next,
            filters => serde_json::json!({ "q": filters.q, "state": if hidden { "hidden" } else { "all" } }),
        },
    ))
}
