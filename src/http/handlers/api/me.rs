use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::http::resources::{Me, Profile};
use crate::models::User;
use crate::support::permission;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<serde_json::Value>> {
    let is_staff = !permission::of(user.id).await?.is_empty();

    Ok(Json(
        json!({ "me": Me::new(&user, is_staff), "profile": Profile::from(&user) }),
    ))
}
