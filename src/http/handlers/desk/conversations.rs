//! The Desk's conversations: metadata only (A13). Bodies stay private; a reported message's text
//! is shown one at a time to staff who may read reports, and every read is audited.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::conversation_desk;
use crate::actions::messages::normalise_handle;
use crate::models::{Conversation, ConversationDeskPolicy, Message, User};

#[laravel::query]
pub struct Filters {
    /// A participant's handle, with or without the @.
    #[default]
    #[validate(max_length(31))]
    person: String,
    before: Option<i64>,
}

pub async fn index(
    Authenticated(staff): Authenticated<User>,
    Query(filters): Query<Filters>,
    request: Request,
) -> laravel::Result<Page> {
    staff.authorize(ConversationDeskPolicy::view, ()).await?;

    let wanted = filters.person.trim();
    let person = match normalise_handle(wanted) {
        Some(handle) => User::query().filter(User::handle.eq(&handle)).first().await?,
        None => None,
    };
    let page = match (wanted.is_empty(), &person) {
        (false, None) => conversation_desk::DeskConversations {
            conversations: Vec::new(),
            next: None,
        },
        _ => conversation_desk::list(person.as_ref().map(|person| person.id), filters.before).await?,
    };
    // Who talked to whom is private too: looking through the list, and above all narrowing it to
    // one person, is written to the audit log like opening a conversation.
    conversation_desk::record_listing(&staff, person.as_ref(), filters.before, &request).await?;

    Ok(inertia::render(
        "Desk/Conversations/Index",
        props! {
            conversations => inertia::merge(page.conversations),
            older => page.next,
            filters => serde_json::json!({ "person": filters.person }),
        },
    ))
}

pub async fn show(
    Authenticated(staff): Authenticated<User>,
    conversation: Conversation,
    request: Request,
) -> laravel::Result<Page> {
    staff.authorize(ConversationDeskPolicy::view, ()).await?;
    let can_read_reported = staff.can(ConversationDeskPolicy::read_reported, ()).await?;
    let detail = conversation_desk::detail(&staff, &conversation, &request).await?;

    Ok(inertia::render(
        "Desk/Conversations/Show",
        props! { detail, can_read_reported },
    ))
}

/// Reveals one reported message to staff allowed to read reports. Called with `fetch`, so the
/// text is shown in place and never written to the session or the page's history.
pub async fn read_reported(
    Authenticated(staff): Authenticated<User>,
    conversation: Conversation,
    message: Message,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    staff.authorize(ConversationDeskPolicy::read_reported, ()).await?;

    Ok(Json(
        conversation_desk::read_reported(&staff, &conversation, &message, &request).await?,
    ))
}
