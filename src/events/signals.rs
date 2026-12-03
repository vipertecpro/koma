//! Live signals for messages. Each goes to the private channels of the people who should hear
//! it, worked out when it happens, and carries ids only: the page fetches anything readable over
//! HTTPS, through the same membership check as every other request. See docs/22-realtime.md.

use laravel::broadcast::{Broadcast, Channel};
use laravel::event::Event;
use serde_json::Value;

fn channels(recipients: &[i64]) -> laravel::Result<Vec<Channel>> {
    recipients
        .iter()
        .map(|id| Channel::private(format!("users.{id}")))
        .collect()
}

/// Something changed that recipients should know about: a message arrived, someone saw it, a
/// conversation was renamed. Delivered by the queue, after the transaction commits.
#[derive(Event)]
#[event(broadcast)]
pub struct Signal {
    #[event(skip)]
    name: &'static str,
    #[event(skip)]
    recipients: Vec<i64>,
    #[event(skip)]
    payload: Value,
}

impl Signal {
    /// `payload` must be a JSON object of ids and counts, never message text.
    pub fn new(name: &'static str, recipients: Vec<i64>, payload: Value) -> Self {
        Self {
            name,
            recipients,
            payload,
        }
    }
}

impl Broadcast for Signal {
    fn broadcast_on(&self) -> laravel::Result<Vec<Channel>> {
        channels(&self.recipients)
    }

    fn broadcast_as(&self) -> &str {
        self.name
    }

    fn broadcast_with(&self) -> laravel::Result<Value> {
        Ok(self.payload.clone())
    }

    fn broadcast_when(&self) -> bool {
        !self.recipients.is_empty()
    }
}

/// Someone is typing. Published straight away rather than queued, since it's stale in seconds,
/// and best-effort: a lost one costs nothing.
#[derive(Event)]
#[event(broadcast(immediately))]
pub struct Typing {
    #[event(skip)]
    recipients: Vec<i64>,
    pub conversation_id: i64,
    pub user_id: i64,
}

impl Typing {
    pub fn new(recipients: Vec<i64>, conversation_id: i64, user_id: i64) -> Self {
        Self {
            recipients,
            conversation_id,
            user_id,
        }
    }
}

impl Broadcast for Typing {
    fn broadcast_on(&self) -> laravel::Result<Vec<Channel>> {
        channels(&self.recipients)
    }

    fn broadcast_as(&self) -> &str {
        "conversation.typing"
    }

    fn broadcast_when(&self) -> bool {
        !self.recipients.is_empty()
    }
}
