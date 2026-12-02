use laravel::db;
use laravel::inertia::{self, Page, props};

use crate::http::resources::{CharacterCard, CharacterDetail, SeriesCard};
use crate::models::{Character, Series};

/// A character's page: who they are, where they appear, and who they appear with.
pub async fn show(character: Character) -> laravel::Result<Page> {
    let appearances = appearances(character.id).await?;
    let costars = match appearances.first() {
        Some(main) => cast(main.id, 12)
            .await?
            .into_iter()
            .filter(|other| other.slug != character.slug)
            .collect(),
        None => Vec::new(),
    };

    Ok(inertia::render(
        "characters/Show",
        props! {
            character => CharacterDetail::from(&character),
            appearances => appearances.iter().map(SeriesCard::from).collect::<Vec<_>>(),
            costars,
        },
    ))
}

/// The series a character appears in, best known first (the catalogue's ids are its ranking).
pub async fn appearances(character_id: i64) -> laravel::Result<Vec<Series>> {
    let ids: Vec<i64> = db::query!(
        "SELECT series_id FROM character_series WHERE character_id = {character_id} ORDER BY series_id LIMIT 24"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    let mut series = Series::query().filter(Series::id.is_in(ids.clone())).get().await?;
    series.sort_by_key(|item| ids.iter().position(|id| *id == item.id));
    Ok(series)
}

/// A series' cast in billing order.
pub async fn cast(series_id: i64, limit: i64) -> laravel::Result<Vec<CharacterCard>> {
    let ids: Vec<i64> = db::query!(
        "SELECT character_id FROM character_series WHERE series_id = {series_id} ORDER BY position LIMIT {limit}"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    let mut people = Character::query()
        .filter(Character::id.is_in(ids.clone()))
        .get()
        .await?;
    people.sort_by_key(|person| ids.iter().position(|id| *id == person.id));
    Ok(people.iter().map(CharacterCard::from).collect())
}
