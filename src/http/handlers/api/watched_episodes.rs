use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::watchlist;
use crate::models::{Series, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    series: Series,
    Params((_, number)): Params<(String, i32)>,
) -> laravel::Result<Json<serde_json::Value>> {
    if number < 1 || number > series.episodes_count {
        return Err(laravel::abort(404));
    }
    let entry = watchlist::mark_watched(&user, &series, number).await?;

    Ok(Json(json!({ "entry": entry })))
}
