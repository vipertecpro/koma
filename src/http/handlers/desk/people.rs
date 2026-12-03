use laravel::auth::Authenticated;
use laravel::db::{self, sqlx::Postgres};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::feed;
use crate::models::{AuditLog, DeskPolicy, Role, Standing, User};
use crate::support::permission;

#[laravel::query]
pub struct Filters {
    #[default]
    q: String,
    #[default]
    standing: String,
    #[default]
    staff: bool,
    #[default]
    verified: bool,
    before: Option<String>,
}

#[derive(Serialize)]
struct Row {
    id: i64,
    name: String,
    handle: String,
    email: String,
    avatar_url: Option<String>,
    standing: Standing,
    verified: bool,
    joined: String,
    followers_count: i64,
}

/// People, newest first, filtered on indexed columns so it stays fast over a million accounts:
/// trigram indexes for name and handle, the lowercase-email index for exact email matches, and
/// keyset pagination on (created_at, id).
pub async fn index(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    user.authorize(DeskPolicy::view_people, ()).await?;

    let (at, id) = parse_cursor(filters.before.as_deref());
    let q = filters.q.trim().to_lowercase();
    let rows = db::default_connection_for::<Postgres>()?
        .query(
            "SELECT id FROM users \
             WHERE ($1 = '' OR handle LIKE '%' || $1 || '%' OR lower(name) LIKE '%' || $1 || '%' OR lower(email) = $1) \
               AND ($2 <> 'active' OR (banned_at IS NULL AND (suspended_until IS NULL OR suspended_until <= (now() AT TIME ZONE 'UTC')))) \
               AND ($2 <> 'suspended' OR suspended_until > (now() AT TIME ZONE 'UTC')) \
               AND ($2 <> 'banned' OR banned_at IS NOT NULL) \
               AND (NOT $3 OR EXISTS (SELECT 1 FROM role_user WHERE role_user.user_id = users.id)) \
               AND (NOT $4 OR verified_at IS NOT NULL) \
               AND (created_at, id) < (to_timestamp($5) AT TIME ZONE 'UTC', $6) \
             ORDER BY created_at DESC, id DESC LIMIT 51",
        )
        .bind(&q)
        .bind(&filters.standing)
        .bind(filters.staff)
        .bind(filters.verified)
        .bind(at)
        .bind(id)
        .select()
        .await?;

    let ids: Vec<i64> = rows
        .iter()
        .map(|row| db::sqlx::Row::try_get::<i64, _>(row, 0))
        .collect::<Result<_, _>>()?;
    let mut users = User::query().filter(User::id.is_in(ids.clone())).get().await?;
    users.sort_by_key(|user| ids.iter().position(|id| *id == user.id));

    let next = (users.len() > 50).then(|| cursor_for(&users[49]));
    let people: Vec<Row> = users.iter().take(50).map(row).collect();

    Ok(inertia::render(
        "Desk/People/Index",
        props! {
            people,
            next,
            filters => serde_json::json!({
                "q": filters.q, "standing": filters.standing, "staff": filters.staff, "verified": filters.verified,
            }),
        },
    ))
}

#[derive(Serialize)]
struct RoleChip {
    id: i64,
    name: String,
}

#[derive(Serialize)]
struct Entry {
    id: i64,
    action: String,
    details: serde_json::Value,
    actor: Option<String>,
    at: String,
}

pub async fn show(Authenticated(viewer): Authenticated<User>, user: User) -> laravel::Result<Page> {
    viewer.authorize(DeskPolicy::view_people, ()).await?;

    let user_id = user.id;
    let roles: Vec<RoleChip> = db::query!(
        "SELECT roles.id, roles.name FROM roles JOIN role_user ON role_user.role_id = roles.id \
         WHERE role_user.user_id = {user_id} ORDER BY roles.id"
    )
    .select()
    .await?
    .iter()
    .map(|row| {
        Ok(RoleChip {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
        })
    })
    .collect::<laravel::Result<_>>()?;

    let history = AuditLog::query()
        .filter(AuditLog::subject_type.eq("user"))
        .filter(AuditLog::subject_id.eq(user.id))
        .order_by(AuditLog::id.desc())
        .limit(20)
        .get()
        .await?;
    let actor_ids: Vec<i64> = history.iter().filter_map(|entry| entry.actor_id).collect();
    let actors = User::query().filter(User::id.is_in(actor_ids)).get().await?;
    let history: Vec<Entry> = history
        .iter()
        .map(|entry| Entry {
            id: entry.id,
            action: entry.action.clone(),
            details: entry.details.clone(),
            actor: entry
                .actor_id
                .and_then(|id| actors.iter().find(|actor| actor.id == id))
                .map(|actor| actor.handle.clone()),
            at: entry.created_at.strftime("%-d %b %Y, %H:%M UTC").to_string(),
        })
        .collect();

    let sessions = db::query!("SELECT count(*) FROM sessions WHERE user_id = {user_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let devices = db::query!("SELECT count(*) FROM api_tokens WHERE user_id = {user_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    // Track B (safety): how many fans have blocked or muted this person. Never who.
    let (blocked_by, muted_by) = crate::actions::blocks::counts_against(user_id).await?;
    let all_roles: Vec<RoleChip> = Role::query()
        .order_by(Role::id.asc())
        .get()
        .await?
        .iter()
        .map(|role| RoleChip {
            id: role.id,
            name: role.name.clone(),
        })
        .collect();

    let for_feed = user.clone();

    Ok(inertia::render(
        "Desk/People/Show",
        props! {
            // Track A: the home feed's health for this person, counts and one timing only.
            feed => inertia::defer(async move || feed::health(&for_feed).await),
            person => serde_json::json!({
                "id": user.id,
                "name": user.name,
                "handle": user.handle,
                "email": user.email,
                "bio": user.bio,
                "avatar_url": user.avatar_url(),
                "standing": user.standing(),
                "verified": user.verified_at.is_some(),
                "email_verified": user.email_verified_at.is_some(),
                "two_factor": user.has_two_factor(),
                "suspended_until": user.suspended_until.map(|at| at.strftime("%-d %B %Y").to_string()),
                "moderation_note": user.moderation_note,
                "followers_count": user.followers_count,
                "following_count": user.following_count,
                "joined": user.created_at.strftime("%-d %B %Y").to_string(),
                "last_seen": user.last_seen_at.map(|at| at.strftime("%-d %b %Y, %H:%M UTC").to_string()),
                "blocked_by": blocked_by,
                "muted_by": muted_by,
            }),
            roles,
            all_roles,
            history,
            sessions,
            devices,
            permissions => permission::of(viewer.id).await?,
            can_moderate => viewer.can(DeskPolicy::moderate, &user).await?,
        },
    ))
}

fn row(user: &User) -> Row {
    Row {
        id: user.id,
        name: user.name.clone(),
        handle: user.handle.clone(),
        email: user.email.clone(),
        avatar_url: user.avatar_url(),
        standing: user.standing(),
        verified: user.verified_at.is_some(),
        joined: user.created_at.strftime("%-d %b %Y").to_string(),
        followers_count: user.followers_count,
    }
}

fn cursor_for(user: &User) -> String {
    format!("{:.6}:{}", user.created_at.as_microsecond() as f64 / 1e6, user.id)
}

/// A moment after every row, as Unix seconds (the year 5138), for the first page...
const FAR_FUTURE: f64 = 1e11;

fn parse_cursor(cursor: Option<&str>) -> (f64, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((at.parse::<f64>().ok()?, id.parse().ok()?)))
        .unwrap_or((FAR_FUTURE, i64::MAX))
}
