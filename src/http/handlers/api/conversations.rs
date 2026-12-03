//! Messages for the app, over `/api/v1` with the phone's token. The same rules as the website's
//! pages, in `actions::messages`; these handlers only shape the answers as JSON.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::messages::{
    self, ConversationList, ConversationView, MembersForm, MessageForm, NewConversation, Pulse, ReadForm, ReceiptsForm,
    RoleForm, SettingsForm, Window,
};
use crate::models::{Conversation, User};

#[laravel::query]
pub struct Listing {
    #[validate(max_length(10))]
    folder: Option<String>,
    before: Option<i64>,
}

/// `before` pages back through older messages; `after` catches up on newer ones.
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

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(listing): Query<Listing>,
) -> laravel::Result<Json<ConversationList>> {
    let requests = listing.folder.as_deref() == Some("requests");

    Ok(Json(messages::list(&user, requests, listing.before).await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewConversation>,
) -> laravel::Result<Json<ConversationView>> {
    let id = match &form.to {
        Some(to) => {
            messages::start_direct(&user, to, form.body.as_deref().unwrap_or(""), form.client_id.as_deref()).await?
        }
        None => messages::create_group(&user, form.name.as_deref().unwrap_or(""), &form.handles).await?,
    };
    let conversation = Conversation::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok(Json(messages::view(&conversation, &user, None).await?))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Query(older): Query<Older>,
) -> laravel::Result<Json<ConversationView>> {
    Ok(Json(messages::view_window(&conversation, &user, window(&older)).await?))
}

/// What an app without a live connection polls, or asks on waking: a version that changes when
/// the inbox or requests change, and the unread numbers for the badge. When the version differs
/// from the one it holds, the app reloads the first page of the list.
pub async fn pulse(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Pulse>> {
    Ok(Json(messages::pulse(user.id).await?))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<SettingsForm>,
) -> laravel::Result<Json<ConversationView>> {
    messages::update_settings(&conversation, &user, &form).await?;
    let conversation = Conversation::find(conversation.id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(Json(messages::view(&conversation, &user, None).await?))
}

pub async fn send(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<MessageForm>,
) -> laravel::Result<Json<Value>> {
    let id = messages::send(&conversation, &user, &form.body, form.client_id.as_deref()).await?;

    Ok(Json(json!({ "id": id })))
}

pub async fn read(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<ReadForm>,
) -> laravel::Result<Json<Value>> {
    let unread = messages::read(&conversation, &user, form.message_id).await?;

    Ok(Json(json!({ "unread": unread })))
}

pub async fn typing(Authenticated(user): Authenticated<User>, conversation: Conversation) -> laravel::Result<Response> {
    messages::typing(&conversation, &user).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
) -> laravel::Result<Json<ConversationView>> {
    messages::open(&conversation, &user).await?;
    messages::accept(&conversation, &user).await?;

    Ok(Json(messages::view(&conversation, &user, None).await?))
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
) -> laravel::Result<Response> {
    messages::decline(&conversation, &user).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn add_members(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<MembersForm>,
) -> laravel::Result<Json<ConversationView>> {
    messages::add_members(&conversation, &user, &form.handles).await?;

    Ok(Json(messages::view(&conversation, &user, None).await?))
}

pub async fn set_role(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    member: User,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Response> {
    messages::set_role(&conversation, &user, &member, &form.role).await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Removes someone from a group, or leaves it when it's you.
pub async fn remove_member(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    member: User,
) -> laravel::Result<Response> {
    match member.id == user.id {
        true => messages::leave(&conversation, &user).await?,
        false => messages::remove_member(&conversation, &user, &member).await?,
    }

    Ok(StatusCode::NO_CONTENT.into_response())
}

/// People the fan follows who may be messaged, and the composer's limits.
pub async fn contacts(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({
        "contacts": messages::contacts(user.id).await?,
        "limits": messages::limits(),
    })))
}

pub async fn receipts(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ReceiptsForm>,
) -> laravel::Result<Json<Value>> {
    messages::set_read_receipts(&user, form.on).await?;

    Ok(Json(json!({ "read_receipts": form.on })))
}
