use laravel::inertia::{self, Page, props};

use crate::actions::explore;

/// `/explore`: this week's tags and series, and the characters most fans hold dear. The same for
/// everyone, so it comes from the cache.
pub async fn show() -> laravel::Result<Page> {
    let explore = explore::get().await?;

    Ok(inertia::render("Explore", props! { explore }))
}
