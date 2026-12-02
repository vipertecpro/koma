use laravel::db;
use laravel::inertia::{self, Page, props};

pub async fn show() -> laravel::Result<Page> {
    let fans = fan_count().await?;

    Ok(inertia::render("Landing", props! { fans }))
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
