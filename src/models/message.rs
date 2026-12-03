use laravel::crypt::Encrypted;
use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// One message in a conversation: text, encrypted at rest, or a small event such as "renamed the
/// group" that carries ids only. Pages read messages through `actions::messages`, which checks
/// membership; this model is for the re-encryption command and The Desk's reported messages.
#[model]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    pub user_id: Option<i64>,
    pub kind: String,
    #[serde(skip)]
    pub body: Option<Encrypted<String>>,
    pub event: Option<Json<Value>>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
