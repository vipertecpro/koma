//! Track C (community): events. Who may see and do what is decided in `actions::events`.

use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;

use crate::actions::events::{self, EventDetail, EventForm};
use crate::actions::posts::Reader;
use crate::models::{Event, User};

#[laravel::query]
pub struct Browse {
    #[validate(max_length(12))]
    kind: Option<String>,
    #[validate(max_length(12))]
    format: Option<String>,
    #[validate(max_length(40))]
    after: Option<String>,
    /// `1` for the events you answered.
    #[validate(max_length(1))]
    mine: Option<String>,
}

/// `/events`: what's coming up, soonest first, or the events you answered.
pub async fn index(auth: Auth<User>, Query(browse): Query<Browse>) -> laravel::Result<InertiaPage> {
    let viewer = auth.user().await?;
    let kind = browse.kind.as_deref().filter(|kind| events::KINDS.contains(kind));
    let format = browse
        .format
        .as_deref()
        .filter(|format| matches!(*format, "online" | "in_person"));
    let mine = browse.mine.as_deref() == Some("1") && viewer.is_some();
    let (found, next) = match (&viewer, mine) {
        (Some(viewer), true) => events::answered_by(viewer.id, browse.after.as_deref()).await?,
        _ => {
            events::upcoming(
                viewer.as_ref().map(|viewer| viewer.id),
                kind,
                format,
                browse.after.as_deref(),
            )
            .await?
        }
    };

    Ok(inertia::render(
        "Events/Index",
        props! {
            events => inertia::merge(found),
            next,
            kind => kind.unwrap_or_default(),
            format => format.unwrap_or_default(),
            mine,
        },
    ))
}

#[laravel::query]
pub struct Hosting {
    #[validate(max_length(70))]
    host: Option<String>,
}

pub async fn create(
    Authenticated(user): Authenticated<User>,
    Query(hosting): Query<Hosting>,
) -> laravel::Result<InertiaPage> {
    Ok(inertia::render(
        "Events/Create",
        props! {
            hosts => events::host_choices(user.id).await?,
            host => hosting.host.unwrap_or_default(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EventForm>,
) -> laravel::Result<Redirect> {
    let id = events::start(&user, events::settings(form)?).await?;

    Ok(Redirect::to(format!("/events/{id}")).with("status", "Your event is up."))
}

/// `/events/{id}`: the event, the reader's answer, and who's going for those allowed to see.
pub async fn show(auth: Auth<User>, event: Event) -> laravel::Result<InertiaPage> {
    let viewer = auth.user().await?.map(|viewer| viewer.id);
    let detail = visible(&event, viewer).await?;
    let going = match detail.can_see_going {
        true => events::going(event.id, viewer).await?,
        false => Vec::new(),
    };

    Ok(inertia::render("Events/Show", props! { event => detail, going }))
}

/// The event as this fan may see it, or not found.
pub(crate) async fn visible(event: &Event, viewer: Option<i64>) -> laravel::Result<EventDetail> {
    events::find(event.id, Reader::Fan(viewer))
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// The event for its host team: not found for anyone who can't see it, forbidden for anyone else.
pub(crate) async fn managing(event: &Event, user: &User) -> laravel::Result<EventDetail> {
    let detail = visible(event, Some(user.id)).await?;
    match detail.can_manage {
        true => Ok(detail),
        false => Err(laravel::abort(403)),
    }
}

pub async fn edit(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<InertiaPage> {
    let detail = managing(&event, &user).await?;

    Ok(inertia::render("Events/Edit", props! { event => detail }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<EventForm>,
) -> laravel::Result<Redirect> {
    managing(&event, &user).await?;
    events::update(&event, events::settings(form)?).await?;

    Ok(Redirect::to(format!("/events/{}", event.id)).with("status", "Saved."))
}

pub async fn cancel(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    managing(&event, &user).await?;
    events::cancel(&event).await?;

    Ok(Redirect::back().with("status", "The event is cancelled."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Rsvp {
    #[validate(required, one_of("going", "interested"))]
    pub status: String,
    pub remind: Option<bool>,
}

pub async fn answer(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<Rsvp>,
) -> laravel::Result<Redirect> {
    visible(&event, Some(user.id)).await?;
    events::answer(&event, &user, &form.status, form.remind).await?;

    Ok(Redirect::back())
}

pub async fn withdraw(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    visible(&event, Some(user.id)).await?;
    events::withdraw(&event, &user).await?;

    Ok(Redirect::back())
}
