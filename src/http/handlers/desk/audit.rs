use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{AuditLog, DeskPolicy, User};

#[laravel::query]
pub struct Filters {
    #[default]
    action: String,
    before: Option<i64>,
}

#[derive(Serialize)]
struct Entry {
    id: i64,
    action: String,
    actor: Option<String>,
    subject: Option<String>,
    details: serde_json::Value,
    ip_address: Option<String>,
    at: String,
}

/// Every staff action, newest first, paged by id. Entries can't be edited or removed: the app's
/// database role has no UPDATE or DELETE on this table.
pub async fn index(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    user.authorize(DeskPolicy::view_audit, ()).await?;

    let mut query = AuditLog::query().order_by(AuditLog::id.desc()).limit(51);

    if !filters.action.is_empty() {
        query = query.filter(AuditLog::action.like(format!("{}%", filters.action)));
    }

    if let Some(before) = filters.before {
        query = query.filter(AuditLog::id.lt(before));
    }

    let rows = query.get().await?;
    let next = (rows.len() > 50).then(|| rows[49].id);
    let people_ids: Vec<i64> = rows
        .iter()
        .flat_map(|row| {
            [
                row.actor_id,
                row.subject_type
                    .as_deref()
                    .filter(|kind| *kind == "user")
                    .and(row.subject_id),
            ]
        })
        .flatten()
        .collect();
    let people = User::query().filter(User::id.is_in(people_ids)).get().await?;
    let handle = |id: Option<i64>| {
        id.and_then(|id| people.iter().find(|person| person.id == id))
            .map(|person| person.handle.clone())
    };

    let entries: Vec<Entry> = rows
        .iter()
        .take(50)
        .map(|row| Entry {
            id: row.id,
            action: row.action.clone(),
            actor: handle(row.actor_id),
            subject: match row.subject_type.as_deref() {
                Some("user") => handle(row.subject_id).map(|handle| format!("@{handle}")),
                Some(kind) => row.subject_id.map(|id| format!("{kind} #{id}")),
                None => None,
            },
            details: row.details.clone(),
            ip_address: row.ip_address.clone(),
            at: row.created_at.strftime("%-d %b %Y, %H:%M:%S UTC").to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Desk/Audit",
        props! { entries, next, action => filters.action },
    ))
}
