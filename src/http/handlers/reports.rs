use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::reports::{self, ReportForm};
use crate::models::User;

/// Reporting a post, a comment or a profile from the report sheet. The reporter goes back where
/// they were, with a line saying it was received; nothing tells the other fan.
pub async fn store(
    Authenticated(me): Authenticated<User>,
    Valid(form): Valid<ReportForm>,
) -> laravel::Result<Redirect> {
    let filed = reports::file(&me, &form).await?;

    Ok(Redirect::back().with("status", filed.message()))
}
