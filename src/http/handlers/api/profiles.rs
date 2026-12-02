use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{follows, oshi, pilgrimage};
use crate::http::handlers::characters::spotlights;
use crate::http::resources::Profile;
use crate::models::{Standing, User};

pub async fn show(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    let following = follows::is_following(me.id, user.id).await?;

    let oshi = match oshi::of(&user).await? {
        Some(character) => spotlights(&[character]).await?.into_iter().next(),
        None => None,
    };

    Ok(Json(json!({
        "profile": Profile::from(&user),
        "oshi": oshi,
        "stamps": pilgrimage::stamps(user.id).await?,
        "following": following,
    })))
}
