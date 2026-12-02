use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, Episode, Series, User};

#[laravel::input]
#[validate(authenticated)]
pub struct EpisodeForm {
    #[validate(required, max_length(160))]
    title: String,
    /// When it aired, as `YYYY-MM-DDTHH:MM` in UTC. Empty for not yet.
    aired_at: Option<String>,
    #[validate(required, min_value(1), max_value(300))]
    duration_minutes: i32,
}

/// Adds the next episode. Numbers stay contiguous, so episode pages and progress always line up.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    series: Series,
    request: ValidRequest<EpisodeForm>,
) -> laravel::Result<Redirect> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let aired_at: Option<Timestamp> = match request.aired_at.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => Some(format!("{value}:00Z").parse()?),
        None => None,
    };
    let number = series.episodes_count + 1;
    let series_id = series.id;

    db::transaction(async |_| {
        create!(Episode {
            series_id,
            number,
            title: request.title.trim(),
            aired_at,
            duration_minutes: request.duration_minutes,
        })
        .await?;
        db::query!("UPDATE series SET episodes_count = episodes_count + 1 WHERE id = {series_id}")
            .update()
            .await?;

        Ok(())
    })
    .await?;
    audit::record(
        &user,
        "episode.created",
        ("series", series.id),
        json!({ "number": number }),
        Some(request.request()),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Episode {number} added.")))
}
