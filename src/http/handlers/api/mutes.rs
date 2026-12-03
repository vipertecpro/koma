use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::blocks;
use crate::models::User;

/// `GET /me/mutes`: the people the signed-in fan has muted, newest first.
pub async fn index(Authenticated(me): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    Ok(Json(json!({ "data": blocks::muted_by_me(me.id).await? })))
}

pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    blocks::refuse_if_hidden(Some(&me), &user).await?;
    blocks::mute(&me, &user).await?;

    Ok(Json(json!({ "muting": true })))
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    blocks::unmute(&me, &user).await?;

    Ok(Json(json!({ "muting": false })))
}
