use laravel::db;
use laravel::inertia::{self, Page, props};

use crate::actions::discovery;
use crate::http::handlers::characters;
use crate::http::resources::SeriesCard;

pub async fn show() -> laravel::Result<Page> {
    let fans = fan_count().await?;
    let featured = discovery::featured().await?;
    let cast = match &featured {
        Some(series) => characters::cast(series.id, 6).await?,
        None => Vec::new(),
    };
    let cards = |series: Vec<crate::models::Series>| series.iter().map(SeriesCard::from).collect::<Vec<_>>();

    Ok(inertia::render(
        "Landing",
        props! {
            fans,
            featured => featured.as_ref().map(|series| serde_json::json!({
                "series": SeriesCard::from(series),
                "synopsis": series.synopsis,
                "synopsis_url": series.synopsis_url,
            })),
            cast,
            popular => cards(discovery::popular(18).await?),
            top_rated => cards(discovery::top_rated(12).await?),
        },
    ))
}

/// Counting a million rows exactly costs tens of milliseconds on every visit. Postgres keeps a
/// planner estimate that ANALYZE refreshes, free to read and close enough for a headline...
async fn fan_count() -> laravel::Result<i64> {
    let estimate = db::query!("SELECT reltuples::bigint FROM pg_class WHERE oid = 'users'::regclass")
        .scalar::<i64>()
        .await?
        .unwrap_or(-1);

    if estimate >= 10_000 {
        return Ok(estimate);
    }

    Ok(db::query!("SELECT count(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}
