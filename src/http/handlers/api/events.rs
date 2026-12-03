//! Track C (community): events for the app, with the website's rules from `actions::events`.
//! `GET /me/events` is what the app schedules local reminders from.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::events::{self, EventForm};
use crate::http::handlers::events::{Rsvp, managing, visible};
use crate::models::{Event, User};

#[laravel::query]
pub struct Browse {
    #[validate(max_length(12))]
    kind: Option<String>,
    #[validate(max_length(12))]
    format: Option<String>,
    #[validate(max_length(40))]
    after: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(browse): Query<Browse>,
) -> laravel::Result<Json<Value>> {
    let (data, next) = events::upcoming(
        Some(user.id),
        browse.kind.as_deref(),
        browse.format.as_deref(),
        browse.after.as_deref(),
    )
    .await?;
    Ok(Json(json!({ "data": data, "next": next })))
}

/// The fan's answered events with the reminders to schedule. See `events::reminders`.
pub async fn mine(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": events::reminders(user.id).await? })))
}

pub async fn hosts(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": events::host_choices(user.id).await? })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EventForm>,
) -> laravel::Result<Json<Value>> {
    let id = events::start(&user, events::settings(form)?).await?;
    let event = Event::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    Ok(Json(json!({ "event": visible(&event, Some(user.id)).await? })))
}

pub async fn show(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "event": visible(&event, Some(user.id)).await? })))
}

/// Who's going, for the host team and for others going.
pub async fn going(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Json<Value>> {
    match visible(&event, Some(user.id)).await?.can_see_going {
        true => Ok(Json(json!({ "data": events::going(event.id, Some(user.id)).await? }))),
        false => Err(laravel::abort(403)),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<EventForm>,
) -> laravel::Result<Json<Value>> {
    managing(&event, &user).await?;
    events::update(&event, events::settings(form)?).await?;
    Ok(Json(json!({ "event": visible(&event, Some(user.id)).await? })))
}

pub async fn cancel(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Json<Value>> {
    managing(&event, &user).await?;
    events::cancel(&event).await?;
    Ok(Json(json!({ "event": visible(&event, Some(user.id)).await? })))
}

/// Going or interested, and whether to remind. `PUT`, so a retry lands in the same place.
pub async fn answer(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<Rsvp>,
) -> laravel::Result<Json<Value>> {
    visible(&event, Some(user.id)).await?;
    Ok(Json(json!(
        events::answer(&event, &user, &form.status, form.remind).await?
    )))
}

pub async fn withdraw(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Json<Value>> {
    visible(&event, Some(user.id)).await?;
    Ok(Json(json!(events::withdraw(&event, &user).await?)))
}
