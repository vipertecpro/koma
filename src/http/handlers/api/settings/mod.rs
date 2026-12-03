pub mod browser_sessions;
pub mod devices;
pub mod email;
pub mod password;
pub mod profile;
pub mod recovery_codes;
pub mod security;
pub mod two_factor;
pub mod two_factor_confirmations;

use laravel::prelude::*;

use crate::actions::tokens;

/// The id of the token this request came with: two-step setup belongs to the phone that started it.
pub(crate) async fn token_id(request: &Request) -> laravel::Result<i64> {
    tokens::current(request)
        .await?
        .map(|token| token.id)
        .ok_or_else(|| laravel::abort(401))
}
