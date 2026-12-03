use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::characters::spotlights;
use crate::actions::{blocks, follows, oshi, pilgrimage};
use crate::http::resources::Profile;
use crate::models::{Standing, User};

pub async fn show(Authenticated(me): Authenticated<User>, user: User) -> laravel::Result<Json<serde_json::Value>> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    // As on the website: someone who blocked you isn't there; someone you blocked shows only who
    // they are, so the app can offer to unblock them.
    let relation = match me.id == user.id {
        true => blocks::Relation::default(),
        false => blocks::relation(me.id, user.id).await?,
    };
    if relation.blocked_by {
        return Err(laravel::abort(404));
    }
    let following = follows::is_following(me.id, user.id).await?;

    let oshi = match (relation.blocking, oshi::of(&user).await?) {
        (false, Some(character)) => spotlights(&[character]).await?.into_iter().next(),
        _ => None,
    };
    let stamps = match relation.blocking {
        true => 0,
        false => pilgrimage::stamps(user.id).await?,
    };

    Ok(Json(json!({
        "profile": Profile::from(&user),
        "oshi": oshi,
        "stamps": stamps,
        "following": following,
        "blocking": relation.blocking,
        "muting": relation.muting,
    })))
}
