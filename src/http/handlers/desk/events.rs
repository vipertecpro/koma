//! Track C (community): events in The Desk. Staff with content moderation see every event,
//! private address included, and suspend the ones that break the rules. Audited in the same
//! transaction as the change.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;

use crate::actions::events;
use crate::actions::posts::Reader;
use crate::models::{DeskPolicy, Event, Hosted, User};

#[laravel::query]
pub struct Filters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    /// "upcoming", "past", "cancelled" or "suspended"; anything else lists every event.
    #[default]
    #[validate(max_length(12))]
    state: String,
    before: Option<i64>,
}

pub async fn index(
    Authenticated(staff): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<InertiaPage> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let state = match filters.state.as_str() {
        "upcoming" | "past" | "cancelled" | "suspended" => filters.state.as_str(),
        _ => "",
    };
    let (rows, next) = events::for_desk(Some(&filters.q), state, filters.before).await?;

    Ok(inertia::render(
        "Desk/Events/Index",
        props! {
            events => rows.iter().map(|row| serde_json::json!({
                "id": row.id,
                "title": row.title,
                "kind": row.kind,
                "online": row.online,
                "city": row.city,
                "starts": row.starts_at.strftime("%-d %b %Y, %H:%M UTC").to_string(),
                "host": row.host,
                "made_by": row.made_by,
                "going_count": row.going_count,
                "cancelled": row.cancelled,
                "suspended": row.suspended,
            })).collect::<Vec<_>>(),
            next,
            filters => serde_json::json!({ "q": filters.q, "state": state }),
        },
    ))
}

/// One event as staff see it: everything, private address included, even while suspended.
pub async fn show(Authenticated(staff): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<InertiaPage> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let event = Event::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let detail = events::find(event.id, Reader::Staff)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let suspended_by = match event.suspended_by {
        Some(id) => User::find(id).await?.map(|user| user.handle),
        None => None,
    };

    Ok(inertia::render(
        "Desk/Events/Show",
        props! {
            event => serde_json::json!({
                "detail": detail,
                "made_by": events::made_by(&event).await?,
                "suspension": event.suspended_at.map(|at: Timestamp| serde_json::json!({
                    "at": at.strftime("%-d %b %Y, %H:%M UTC").to_string(),
                    "by": suspended_by,
                    "reason": event.suspension_reason,
                })),
            }),
            going => events::going(event.id, None).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Reason {
    #[validate(required, max_length(300))]
    reason: String,
}

pub async fn suspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Reason>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let event = Event::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::event(id, staff.id, false).await?)
        .await?;
    events::suspend(&staff, &event, request.reason.trim(), request.request()).await?;

    Ok(Redirect::back().with("status", "Event suspended."))
}

pub async fn unsuspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let event = Event::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::event(id, staff.id, true).await?)
        .await?;
    events::unsuspend(&staff, &event, &request).await?;

    Ok(Redirect::back().with("status", "Event restored."))
}
