use laravel::auth::Authenticated;
use laravel::db::{self, Json};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Field, RuleError, ValidRequest, ValidationRule};
use serde_json::json;

use crate::actions::audit;
use crate::http::resources::SeriesCard;
use crate::models::{DeskPolicy, Series, User};
use crate::support::genres;

#[laravel::query]
pub struct Search {
    #[default]
    q: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SeriesForm {
    #[validate(required, max_length(160))]
    title: String,
    #[validate(max_length(160))]
    title_native: Option<String>,
    synopsis: Option<String>,
    #[validate(required, one_of("tv", "movie", "ova", "ona"))]
    format: String,
    #[validate(required, one_of("airing", "finished", "upcoming"))]
    status: String,
    #[validate(one_of("winter", "spring", "summer", "fall"))]
    season: Option<String>,
    #[validate(min_value(1950), max_value(2100))]
    year: Option<i32>,
    #[validate(required, one_of("JP", "CN", "KR"), label = "origin")]
    country: String,
    /// Left empty, it is filled from the year and season.
    #[validate(PremiereRange, label = "premiere date")]
    premiered_on: Option<Date>,
    #[validate(max_length(80))]
    studio: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[validate(required, min_value(1), max_value(365))]
    spoiler_window_days: i32,
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Page> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let mut query = Series::query().order_by(Series::id.desc()).limit(50);
    if !search.q.trim().is_empty() {
        let pattern = crate::actions::browse::title_pattern(&search.q);
        query = query.filter(db::raw!("lower(title) LIKE {pattern}"));
    }
    let series: Vec<SeriesCard> = query.get().await?.iter().map(SeriesCard::from).collect();

    Ok(inertia::render(
        "Desk/Catalogue/Index",
        props! { series, q => search.q },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    Ok(inertia::render(
        "Desk/Catalogue/Edit",
        props! {
            series => None::<SeriesCard>,
            synopsis => None::<String>,
            window => 30,
            premiered_on => None::<Date>,
            genres => genres::CATALOGUE_GENRES,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    request: ValidRequest<SeriesForm>,
) -> laravel::Result<Redirect> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let slug = unique_slug(&request.title, None).await?;
    let series = create!(Series {
        slug: &slug,
        title: request.title.trim(),
        title_native: request.title_native.as_deref(),
        synopsis: request.synopsis.as_deref(),
        format: &request.format,
        status: &request.status,
        season: request.season.as_deref(),
        year: request.year,
        studio: request.studio.as_deref(),
        genres: Json(known(&request.genres)),
        spoiler_window_days: request.spoiler_window_days,
        country: &request.country,
        premiered_on: request.premiere(),
    })
    .await?;
    audit::record(
        &user,
        "series.created",
        ("series", series.id),
        details(&series),
        Some(request.request()),
    )
    .await?;

    Ok(redirect!(edit, &series).with("status", "Series added. Now add its episodes."))
}

pub async fn edit(Authenticated(user): Authenticated<User>, series: Series) -> laravel::Result<Page> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let episodes = crate::models::Episode::query()
        .filter(crate::models::Episode::series_id.eq(series.id))
        .order_by(crate::models::Episode::number.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Desk/Catalogue/Edit",
        props! {
            series => Some(SeriesCard::from(&series)),
            synopsis => series.synopsis.clone(),
            window => series.spoiler_window_days,
            premiered_on => series.premiered_on,
            genres => genres::CATALOGUE_GENRES,
            episodes => episodes.iter().map(crate::http::resources::EpisodeLine::from).collect::<Vec<_>>(),
            places => crate::actions::pilgrimage::places(series.id, None).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut series: Series,
    request: ValidRequest<SeriesForm>,
) -> laravel::Result<Redirect> {
    user.authorize(DeskPolicy::edit_catalogue, ()).await?;

    let was = json!({ "country": series.country, "premiered_on": series.premiered_on });
    // The form shows the stored date, so when that is still the guess from the old year and
    // season, a corrected year or season should move it too.
    let premiered_on = match request.premiered_on {
        Some(date) if Some(date) == season_start(series.year, series.season.as_deref()) => {
            season_start(request.year, request.season.as_deref())
        }
        _ => request.premiere(),
    };
    update!(series {
        title: request.title.trim(),
        title_native: request.title_native.as_deref(),
        synopsis: request.synopsis.as_deref(),
        format: &request.format,
        status: &request.status,
        season: request.season.as_deref(),
        year: request.year,
        studio: request.studio.as_deref(),
        genres: Json(known(&request.genres)),
        spoiler_window_days: request.spoiler_window_days,
        country: &request.country,
        premiered_on,
    })
    .await?;
    let mut details = details(&series);
    details["was"] = was;
    audit::record(
        &user,
        "series.updated",
        ("series", series.id),
        details,
        Some(request.request()),
    )
    .await?;

    Ok(Redirect::back().with("status", "Saved."))
}

impl SeriesForm {
    /// The date given, or the first day of the season the series started in.
    fn premiere(&self) -> Option<Date> {
        self.premiered_on
            .or_else(|| season_start(self.year, self.season.as_deref()))
    }
}

fn season_start(year: Option<i32>, season: Option<&str>) -> Option<Date> {
    let month = match season {
        Some("spring") => 4,
        Some("summer") => 7,
        Some("fall") => 10,
        _ => 1,
    };
    Date::new(i16::try_from(year?).ok()?, month, 1).ok()
}

/// The years `year` allows: a typo such as 2205 would otherwise pin a series to the top of Newest.
struct PremiereRange;

impl ValidationRule for PremiereRange {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            // ISO dates with four-digit years sort as text.
            Some(date) if !("1950-01-01"..="2100-12-31").contains(&date) => {
                Err(field.reject("The :attribute must be between 1950 and 2100."))
            }
            _ => Ok(()),
        }
    }
}

fn details(series: &Series) -> serde_json::Value {
    json!({
        "title": series.title,
        "country": series.country,
        "premiered_on": series.premiered_on,
    })
}

fn known(chosen: &[String]) -> Vec<String> {
    chosen
        .iter()
        .filter(|genre| genres::is_catalogue_genre(genre))
        .cloned()
        .collect()
}

/// "Starfall Academy" becomes `starfall-academy`, or `starfall-academy-2` when that's taken.
async fn unique_slug(title: &str, except: Option<i64>) -> laravel::Result<String> {
    let base: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() {
        "series".to_owned()
    } else {
        base.chars().take(100).collect()
    };

    let mut candidate = base.clone();
    let mut suffix = 2;
    while let Some(existing) = Series::first_where(Series::slug.eq(candidate.as_str())).await? {
        if Some(existing.id) == except {
            break;
        }
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }

    Ok(candidate)
}
