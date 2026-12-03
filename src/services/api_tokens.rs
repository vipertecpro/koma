use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::db;
use laravel::prelude::*;

use crate::actions::tokens;
use crate::models::{Standing, User};

/// Authenticates the mobile app's requests by the `Authorization: Bearer koma_...` header. A token
/// lasts while it's used: each request moves its expiry 90 days on. A suspended or banned fan's
/// token answers nothing, even before the Desk revokes it, and neither does a `setup` token or
/// one held by an account that isn't set up (it changed its email and hasn't verified the new one,
/// or holds a token from before that rule existed).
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
            // The columns hold UTC without a zone, as `tokens::issue` writes them from the app's
            // clock, so the database's own clock is read in UTC too, whatever the session's zone.
            "UPDATE api_tokens SET last_used_at = (now() AT TIME ZONE 'UTC'), expires_at = (now() AT TIME ZONE 'UTC') + interval '90 days' \
             WHERE token_hash = {hash} AND expires_at > (now() AT TIME ZONE 'UTC') AND scope = 'full' \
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

/// The guard on the few endpoints an account needs before it's set up: checking where it stands,
/// verifying its email, resending the code and the welcome steps. It takes any live token of an
/// active account, `setup` or `full` (a fan who changed their email verifies the new one with the
/// phone they're already signed in on). A `setup` token's expiry is never moved on.
#[singleton]
pub struct SetupTokens;

impl RequestGuard for SetupTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let hash = tokens::hash(token);
        let row = db::query!(
            "UPDATE api_tokens SET last_used_at = (now() AT TIME ZONE 'UTC'), expires_at = CASE scope \
             WHEN 'full' THEN (now() AT TIME ZONE 'UTC') + interval '90 days' ELSE expires_at END \
             WHERE token_hash = {hash} AND expires_at > (now() AT TIME ZONE 'UTC') \
             RETURNING user_id"
        )
        .scalar::<i64>()
        .await?;

        match row {
            Some(user_id) => Ok(User::find(user_id)
                .await?
                .filter(|user| user.standing() == Standing::Active)),
            None => Ok(None),
        }
    }
}
