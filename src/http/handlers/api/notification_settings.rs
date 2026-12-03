use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::notifications::{self, SettingForm};
use crate::models::User;

/// Which kinds of notification the fan gets.
pub async fn index(Authenticated(fan): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "settings": notifications::settings(&fan).await? })))
}

/// Turns one kind on or off. The website's Settings page calls this too.
pub async fn update(
    Authenticated(fan): Authenticated<User>,
    Valid(form): Valid<SettingForm>,
) -> laravel::Result<Json<Value>> {
    notifications::set(&fan, &form).await?;

    Ok(Json(json!({ "settings": notifications::settings(&fan).await? })))
}
