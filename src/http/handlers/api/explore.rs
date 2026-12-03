use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::explore::{self, Explore};
use crate::models::User;

/// `GET /api/v1/explore`: the Explore page's data.
pub async fn show(Authenticated(_fan): Authenticated<User>) -> laravel::Result<Json<Explore>> {
    Ok(Json(explore::get().await?))
}
