use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::db;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::User;

/// Authenticates the mobile app's requests by the `Authorization: Bearer koma_...` header.
#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let hash = tokens::hash(token);
        let row = db::query!(
            "UPDATE api_tokens SET last_used_at = now() \
             WHERE token_hash = {hash} AND (expires_at IS NULL OR expires_at > now()) \
             RETURNING user_id"
        )
        .scalar::<i64>()
        .await?;

        match row {
            Some(user_id) => User::find(user_id).await,
            None => Ok(None),
        }
    }
}
