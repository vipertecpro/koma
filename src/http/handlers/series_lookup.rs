use laravel::db;
use laravel::prelude::*;
use serde::Serialize;

#[laravel::query]
pub struct Lookup {
    #[default]
    #[validate(max_length(100))]
    q: String,
}

#[derive(Serialize, db::FromRow)]
pub struct SeriesOption {
    slug: String,
    title: String,
    year: Option<i32>,
    episodes_count: i32,
    theme_colour: Option<String>,
    cover_url: Option<String>,
}

/// The composer's series picker: the eight most-watched titles containing what was typed.
pub async fn index(Query(lookup): Query<Lookup>) -> laravel::Result<Json<Vec<SeriesOption>>> {
    let q = lookup.q.trim().to_lowercase();
    if q.chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }
    let pattern = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));

    let options = db::query!(
        "SELECT slug, title, year, episodes_count, theme_colour, cover_url FROM series \
         WHERE lower(title) LIKE {pattern} ORDER BY watchers_count DESC, id LIMIT 8"
    )
    .select_as::<SeriesOption>()
    .await?;

    Ok(Json(options))
}
