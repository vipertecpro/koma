use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::db;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::{Standing, User};

/// Authenticates the mobile app's requests by the `Authorization: Bearer koma_...` header. A token
/// lasts while it's used: each request moves its expiry 90 days on. A suspended or banned fan's
/// token answers nothing, even before the Desk revokes it, and neither does one held by an
/// account that never verified its email (tokens issued before that rule existed).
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
            "UPDATE api_tokens SET last_used_at = now(), expires_at = now() + interval '90 days' \
             WHERE token_hash = {hash} AND expires_at > now() \
             RETURNING user_id"
        )
        .scalar::<i64>()
        .await?;

        match row {
            Some(user_id) => Ok(User::find(user_id)
                .await?
                .filter(|user| user.standing() == Standing::Active && user.is_set_up())),
            None => Ok(None),
        }
    }
}
