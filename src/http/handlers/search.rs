use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::search::{self, Kind, Results};
use crate::models::User;

/// `?q=…&kind=…&page=…`. Anything unusable falls back: a missing or long `q` searches nothing,
/// an unknown `kind` searches everything, a bad `page` is the first.
#[laravel::query]
pub struct SearchQuery {
    #[default]
    #[validate(max_length(200))]
    pub q: String,
    #[default]
    #[validate(max_length(20))]
    pub kind: String,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: i64,
}

/// `/search`: every kind at once, or one kind a page at a time. Public, like the pages it finds.
pub async fn index(auth: Auth<User>, Query(query): Query<SearchQuery>) -> laravel::Result<Page> {
    let viewer = auth.user().await?.map(|user| user.id);
    let results = search::run(&query.q, Kind::parse(&query.kind), query.page, search::ALL, viewer).await?;

    Ok(inertia::render("Search", props! { results }))
}

/// The header's quick search: a few of each kind as JSON, for the list under the search field.
pub async fn quick(auth: Auth<User>, Query(query): Query<SearchQuery>) -> laravel::Result<Json<Results>> {
    let viewer = auth.user().await?.map(|user| user.id);
    Ok(Json(search::run(&query.q, Kind::All, 1, search::QUICK, viewer).await?))
}
