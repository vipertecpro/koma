use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::follows;
use crate::http::resources::Profile;
use crate::models::{Standing, User};

pub async fn show(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    let following = follows::is_following(me.id, user.id).await?;

    Ok(Json(json!({ "profile": Profile::from(&user), "following": following })))
}
