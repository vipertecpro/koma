//! The website's messages pages. Every route that names a conversation goes through
//! `messages::open` (inside each action), so someone who isn't in it gets the same "not found" as
//! for a conversation that doesn't exist. See docs/23-messages.md.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::messages::{
    self, MembersForm, MessageForm, NewConversation, ReadForm, ReceiptsForm, RoleForm, SettingsForm, Window,
};
use crate::models::{Conversation, User};

#[laravel::query]
pub struct Listing {
    #[validate(max_length(10))]
    folder: Option<String>,
    before: Option<i64>,
}

/// `before` pages back through older messages; `after` catches up on newer ones after the page
/// lost its live connection.
#[laravel::query]
pub struct Older {
    before: Option<i64>,
    after: Option<i64>,
}

fn window(older: &Older) -> Window {
    match older.after {
        Some(after) => Window::After(after),
        None => Window::Before(older.before),
    }
}

#[laravel::query]
pub struct Compose {
    #[validate(max_length(40))]
    to: Option<String>,
    #[default]
    group: bool,
}

fn at(conversation_id: i64) -> String {
    format!("/messages/{conversation_id}")
}

/// The inbox, or the requests folder.
pub async fn index(Authenticated(user): Authenticated<User>, Query(listing): Query<Listing>) -> laravel::Result<Page> {
    let requests = listing.folder.as_deref() == Some("requests");

    Ok(inertia::render(
        "Messages/Index",
        props! { list => messages::list(&user, requests, listing.before).await? },
    ))
}

/// The composer: a message to one person, or a new group.
pub async fn create(Authenticated(user): Authenticated<User>, Query(compose): Query<Compose>) -> laravel::Result<Page> {
    let to = match &compose.to {
        Some(handle) => messages::recipient(user.id, handle).await?,
        None => None,
    };

    Ok(inertia::render(
        "Messages/New",
        props! {
            mode => if compose.group { "group" } else { "direct" },
            to,
            contacts => messages::contacts(user.id).await?,
            limits => messages::limits(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewConversation>,
) -> laravel::Result<Redirect> {
    let id = match &form.to {
        Some(to) => {
            messages::start_direct(&user, to, form.body.as_deref().unwrap_or(""), form.client_id.as_deref()).await?
        }
        None => messages::create_group(&user, form.name.as_deref().unwrap_or(""), &form.handles).await?,
    };

    Ok(Redirect::to(at(id)))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Query(older): Query<Older>,
) -> laravel::Result<Page> {
    let view = messages::view_window(&conversation, &user, window(&older)).await?;

    Ok(inertia::render(
        "Messages/Show",
        props! { conversation => view, limits => messages::limits() },
    ))
}

pub async fn send(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<MessageForm>,
) -> laravel::Result<Redirect> {
    messages::send(&conversation, &user, &form.body, form.client_id.as_deref()).await?;

    Ok(Redirect::to(at(conversation.id)))
}

/// The badge's question, asked by `fetch` when a signal arrives, the tab comes back, or the live
/// connection is down: see `messages::pulse`.
pub async fn pulse(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<messages::Pulse>> {
    Ok(Json(messages::pulse(user.id).await?))
}

/// Called by the page with `fetch` as messages scroll into view, so reading never reloads it.
pub async fn read(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<ReadForm>,
) -> laravel::Result<Json<serde_json::Value>> {
    let unread = messages::read(&conversation, &user, form.message_id).await?;

    Ok(Json(json!({ "unread": unread })))
}

pub async fn typing(Authenticated(user): Authenticated<User>, conversation: Conversation) -> laravel::Result<Response> {
    messages::typing(&conversation, &user).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn accept(Authenticated(user): Authenticated<User>, conversation: Conversation) -> laravel::Result<Redirect> {
    messages::open(&conversation, &user).await?;
    messages::accept(&conversation, &user).await?;

    Ok(Redirect::to(at(conversation.id)))
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
) -> laravel::Result<Redirect> {
    messages::decline(&conversation, &user).await?;

    Ok(Redirect::to("/messages?folder=requests").with("status", "Request declined."))
}

/// A conversation's settings: its name, timer and members.
pub async fn settings(Authenticated(user): Authenticated<User>, conversation: Conversation) -> laravel::Result<Page> {
    let view = messages::view(&conversation, &user, None).await?;

    Ok(inertia::render(
        "Messages/Settings",
        props! {
            conversation => json!({
                "id": view.id,
                "kind": view.kind,
                "name": view.name,
                "title": view.title,
                "role": view.role,
                "status": view.status,
                "members": view.members,
                "members_count": view.members_count,
                "disappear_after": view.disappear_after,
                "read_receipts": view.read_receipts,
            }),
            contacts => messages::contacts(user.id).await?,
            limits => messages::limits(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<SettingsForm>,
) -> laravel::Result<Redirect> {
    messages::update_settings(&conversation, &user, &form).await?;

    Ok(Redirect::back().with("status", "Saved."))
}

pub async fn add_members(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<MembersForm>,
) -> laravel::Result<Redirect> {
    messages::add_members(&conversation, &user, &form.handles).await?;

    Ok(Redirect::back().with("status", "Added."))
}

pub async fn set_role(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    member: User,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Redirect> {
    messages::set_role(&conversation, &user, &member, &form.role).await?;

    Ok(Redirect::back())
}

/// Removes someone from a group, or leaves it when it's you.
pub async fn remove_member(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    member: User,
) -> laravel::Result<Redirect> {
    if member.id == user.id {
        messages::leave(&conversation, &user).await?;
        return Ok(Redirect::to("/messages").with("status", "You left the group."));
    }
    messages::remove_member(&conversation, &user, &member).await?;

    Ok(Redirect::back().with("status", "Removed."))
}

pub async fn receipts(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ReceiptsForm>,
) -> laravel::Result<Redirect> {
    messages::set_read_receipts(&user, form.on).await?;

    Ok(Redirect::back().with(
        "status",
        if form.on {
            "Read receipts are on."
        } else {
            "Read receipts are off."
        },
    ))
}
