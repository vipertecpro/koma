use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::User;
use crate::support::permission;

#[derive(Serialize)]
struct Numbers {
    fans: i64,
    joined_today: i64,
    verified: i64,
    suspended: i64,
    banned: i64,
    staff: i64,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let row = db::query!(
        "SELECT \
           (SELECT reltuples::bigint FROM pg_class WHERE oid = 'users'::regclass), \
           (SELECT count(*) FROM users WHERE created_at > (now() AT TIME ZONE 'UTC') - interval '1 day'), \
           (SELECT count(*) FROM users WHERE verified_at IS NOT NULL), \
           (SELECT count(*) FROM users WHERE suspended_until > (now() AT TIME ZONE 'UTC')), \
           (SELECT count(*) FROM users WHERE banned_at IS NOT NULL), \
           (SELECT count(DISTINCT user_id) FROM role_user)"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("overview query returned nothing"))?;

    let numbers = Numbers {
        fans: row.try_get::<i64>(0)?.max(0),
        joined_today: row.try_get(1)?,
        verified: row.try_get(2)?,
        suspended: row.try_get(3)?,
        banned: row.try_get(4)?,
        staff: row.try_get(5)?,
    };
    let permissions = permission::of(user.id).await?;

    Ok(inertia::render("Desk/Overview", props! { numbers, permissions }))
}
