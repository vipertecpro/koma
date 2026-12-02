use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{spoilers, watchlist};
use crate::http::resources::{EpisodeLine, SeriesCard};
use crate::models::{Episode, Series, User};

/// One episode's page. Its discussion (posts arrive in M3) stays behind the spoiler shield until
/// the fan's watchlist says they've seen it, or the series' spoiler window has passed.
pub async fn show(
    auth: Auth<User>,
    series: Series,
    Params((_, number)): Params<(String, i32)>,
) -> laravel::Result<Page> {
    let Some(episode) = Episode::query()
        .filter(Episode::series_id.eq(series.id))
        .filter(Episode::number.eq(number))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let viewer = auth.user().await?;
    let entry = match &viewer {
        Some(viewer) => watchlist::entry(viewer.id, series.id).await?,
        None => None,
    };
    let covered = spoilers::is_covered(
        entry.as_ref().map(|entry| entry.progress()),
        episode.number,
        episode.aired_at,
        series.spoiler_window_days,
        laravel::now().timestamp(),
    );

    Ok(inertia::render(
        "series/Episode",
        props! {
            series => SeriesCard::from(&series),
            episode => EpisodeLine::from(&episode),
            covered,
            previous => (episode.number > 1).then_some(episode.number - 1),
            next => (episode.number < series.episodes_count).then_some(episode.number + 1),
            entry,
        },
    ))
}
