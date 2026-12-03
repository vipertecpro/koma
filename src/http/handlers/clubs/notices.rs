use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::clubs::{self, NoticeForm};
use crate::http::handlers::clubs::moderating;
use crate::models::{Club, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<NoticeForm>,
) -> laravel::Result<Redirect> {
    moderating(&club, &user).await?;
    clubs::post_notice(&club, &user, form).await?;

    Ok(Redirect::back().with("status", "Notice posted."))
}

/// Takes a notice down. The notice is looked up inside this club, so another club's notice
/// answers not found.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, notice_id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    moderating(&club, &user).await?;
    match clubs::delete_notice(&club, notice_id).await? {
        true => Ok(Redirect::back().with("status", "Notice taken down.")),
        false => Err(laravel::abort(404)),
    }
}
