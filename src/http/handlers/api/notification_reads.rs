use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::notifications;
use crate::models::User;

/// Which notifications to mark read: one, or all of them when `id` is left out.
#[laravel::input]
#[validate(authenticated)]
pub struct ReadForm {
    #[validate(min_value(1))]
    pub id: Option<i64>,
}

/// Marks one notification, or all of them, read and answers with the unread count now. Someone
/// else's notification is a 404, the same as one that never existed.
pub async fn store(
    Authenticated(fan): Authenticated<User>,
    Valid(form): Valid<ReadForm>,
) -> laravel::Result<Json<Value>> {
    match form.id {
        Some(id) => {
            if !notifications::read_one(&fan, id).await? {
                return Err(laravel::abort(404));
            }
        }
        None => {
            notifications::read_all(&fan).await?;
        }
    }

    Ok(Json(json!({ "unread": notifications::unread(fan.id).await? })))
}
