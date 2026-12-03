use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::blocks;
use crate::models::User;

/// `GET /me/blocks`: the people the signed-in fan has blocked, newest first.
pub async fn index(Authenticated(me): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    Ok(Json(json!({ "data": blocks::blocked_by_me(me.id).await? })))
}

pub async fn store(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    if blocks::relation(me.id, user.id).await?.blocked_by {
        return Err(laravel::abort(404));
    }
    blocks::block(&me, &user).await?;

    Ok(Json(json!({ "blocking": true })))
}

pub async fn destroy(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    blocks::unblock(&me, &user).await?;

    Ok(Json(json!({ "blocking": false })))
}
