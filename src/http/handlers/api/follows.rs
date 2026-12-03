use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{blocks, follows};
use crate::models::User;

pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    blocks::refuse_if_hidden(Some(&me), &user).await?;
    follows::follow(&me, &user).await?;

    Ok(Json(json!({ "following": true })))
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    follows::unfollow(&me, &user).await?;

    Ok(Json(json!({ "following": false })))
}
