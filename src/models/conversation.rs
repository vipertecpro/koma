use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

/// A private conversation: two people (`direct`) or a small group. Who is in it, and how far each
/// has read, lives in `conversation_members`; see `actions::messages`.
#[model]
pub struct Conversation {
    pub id: i64,
    pub kind: String,
    /// A group's name, encrypted with the app key like message bodies.
    #[serde(skip)]
    pub name: Option<Encrypted<String>>,
    pub direct_key: Option<String>,
    pub created_by: Option<i64>,
    /// Seconds new messages last: 86,400 (a day), 604,800 (a week) or none.
    pub disappear_after: Option<i32>,
    #[default]
    pub members_count: i32,
    #[default]
    pub messages_count: i32,
    pub last_message_id: Option<i64>,
    pub last_message_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Conversation {
    pub fn is_group(&self) -> bool {
        self.kind == "group"
    }
}

use laravel::auth::{Access, policy};

use crate::models::User;
use crate::support::permission::{self, Permission};

/// What staff may see of private conversations in The Desk: who was in one and when, with
/// `conversations.view`; the text of a message someone reported, with `messages.read_reported`.
/// Nobody reads anything else. Anyone without Desk access gets "not found" from the Desk itself.
pub struct ConversationDeskPolicy;

#[policy]
impl ConversationDeskPolicy {
    pub async fn view(user: &User) -> laravel::Result<Access> {
        holds(user, Permission::ConversationsView).await
    }

    pub async fn read_reported(user: &User) -> laravel::Result<Access> {
        let view = holds(user, Permission::ConversationsView).await?;
        match view.allowed() {
            true => holds(user, Permission::MessagesReadReported).await,
            false => Ok(view),
        }
    }
}

async fn holds(user: &User, needed: Permission) -> laravel::Result<Access> {
    Ok(match permission::of(user.id).await?.contains(&needed) {
        true => Access::allow(),
        false => Access::deny(format!("Your role doesn't include \"{}\".", needed.label())),
    })
}
