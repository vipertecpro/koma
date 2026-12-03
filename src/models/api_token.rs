use laravel::model::model;
use laravel::time::Timestamp;

/// A personal access token for the mobile app. Only the SHA-256 hash is stored, so a leaked
/// database never hands out working tokens.
#[model]
pub struct ApiToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Timestamp,
    /// `full`, or `setup` for an account still verifying its email or choosing its interests
    /// (see `actions::tokens`).
    #[default]
    pub scope: String,
    pub created_at: Timestamp,
}
