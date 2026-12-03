use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::search::{self, Kind, Results};
use crate::http::handlers::search::SearchQuery;
use crate::models::User;

/// `GET /api/v1/search?q=&kind=&page=`: the search page's results.
pub async fn index(
    Authenticated(fan): Authenticated<User>,
    Query(query): Query<SearchQuery>,
) -> laravel::Result<Json<Results>> {
    Ok(Json(
        search::run(
            &query.q,
            Kind::parse(&query.kind),
            query.page,
            search::ALL,
            Some(fan.id),
        )
        .await?,
    ))
}

/// `GET /api/v1/search/quick?q=`: a few of each kind, for search-as-you-type.
pub async fn quick(
    Authenticated(fan): Authenticated<User>,
    Query(query): Query<SearchQuery>,
) -> laravel::Result<Json<Results>> {
    Ok(Json(
        search::run(&query.q, Kind::All, 1, search::QUICK, Some(fan.id)).await?,
    ))
}
