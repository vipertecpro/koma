use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::actions::blocks;
use crate::http::resources::{Profile, SeriesCard};
use crate::models::{Series, Standing, User};

#[derive(Serialize)]
struct Line {
    series: SeriesCard,
    status: String,
    progress: i32,
    score: Option<i16>,
}

/// `/@handle/watchlist`, grouped by status in the page.
pub async fn show(auth: Auth<User>, user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }
    blocks::refuse_if_hidden(auth.user().await?.as_ref(), &user).await?;

    let user_id = user.id;
    let rows = db::query!(
        "SELECT series_id, status, progress, score FROM watchlist_entries \
         WHERE user_id = {user_id} ORDER BY updated_at DESC LIMIT 300"
    )
    .select()
    .await?;

    let mut entries = Vec::new();
    for row in &rows {
        entries.push((
            row.try_get::<i64>(0)?,
            row.try_get::<String>(1)?,
            row.try_get::<i32>(2)?,
            row.try_get::<Option<i16>>(3)?,
        ));
    }

    let ids: Vec<i64> = entries.iter().map(|entry| entry.0).collect();
    let series = Series::query().filter(Series::id.is_in(ids)).get().await?;
    let lines: Vec<Line> = entries
        .into_iter()
        .filter_map(|(id, status, progress, score)| {
            let series = series.iter().find(|series| series.id == id)?;
            Some(Line {
                series: SeriesCard::from(series),
                status,
                progress,
                score,
            })
        })
        .collect();

    Ok(inertia::render(
        "Profiles/Watchlist",
        props! { profile => Profile::from(&user), lines },
    ))
}
