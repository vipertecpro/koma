use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, Place, Series, User};

/// Takes a place off a series. Wikidata's narrative locations are sometimes wrong (a studio's
/// city, a place only named once); the place itself and its stamps stay.
pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    series: Series,
    place: Place,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let (series_id, place_id) = (series.id, place.id);
    let removed = db::query!("DELETE FROM place_series WHERE series_id = {series_id} AND place_id = {place_id}")
        .delete()
        .await?;
    if removed == 0 {
        return Err(laravel::abort(404));
    }
    audit::record(
        &staff,
        "place.removed",
        ("series", series.id),
        json!({ "place": place.name, "wikidata_id": place.wikidata_id }),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("{} is no longer listed for {}.", place.name, series.title),
    ))
}
