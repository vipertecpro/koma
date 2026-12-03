use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::comments;
use crate::models::{Comment, CommentPolicy, User};

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
) -> laravel::Result<Json<serde_json::Value>> {
    user.authorize(CommentPolicy::delete, &comment).await?;
    comments::delete(&comment).await?;

    Ok(Json(json!({ "deleted": true })))
}
