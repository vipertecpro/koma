//! What Koma knows about a character for one fan: their 推し card, the bonds a character page
//! shows, where a character appears and who with, and the cast of a series.

use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::birthdays;
use crate::http::resources::{CharacterCard, CharacterSpotlight, SeriesBrief};
use crate::models::{Character, Series, User};

/// The fan's 推し on their home screen: who, since when, and how long until their birthday.
#[derive(Clone, Debug, Serialize)]
pub struct OshiCard {
    pub character: CharacterSpotlight,
    pub since: Option<String>,
    pub birthday: Option<Birthday>,
    pub wished: bool,
}

pub async fn oshi_card(user: &User, today: Date) -> laravel::Result<Option<OshiCard>> {
    let Some(character) = crate::actions::oshi::of(user).await? else {
        return Ok(None);
    };
    let bonds = bonds(&character, Some(user), today).await?;
    let spotlight = spotlights(std::slice::from_ref(&character)).await?.into_iter().next();

    Ok(spotlight.map(|character| OshiCard {
        character,
        since: bonds.oshi_since,
        wished: bonds.wishes.is_some_and(|wishes| wishes.mine),
        birthday: bonds.birthday,
    }))
}

/// What ties fans to a character: their birthday, how many hold them dearest, and, on the day,
/// how many have wished them a happy birthday.
#[derive(Clone, Debug, Serialize)]
pub struct Bonds {
    pub birthday: Option<Birthday>,
    pub oshi_count: i32,
    /// Whether they are the viewer's 推し, and since when ("March 2026").
    pub is_oshi: bool,
    pub oshi_since: Option<String>,
    /// Only on the day.
    pub wishes: Option<Wishes>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Birthday {
    pub label: String,
    /// For the app's yearly reminder.
    pub month: i16,
    pub day: i16,
    pub today: bool,
    pub days_until: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Wishes {
    pub count: i64,
    pub mine: bool,
}

pub async fn bonds(character: &Character, viewer: Option<&User>, today: Date) -> laravel::Result<Bonds> {
    let birthday = match (
        birthdays::label(character),
        birthdays::days_until(character, today),
        character.birth_month.zip(character.birth_day),
    ) {
        (Some(label), Some(days_until), Some((month, day))) => Some(Birthday {
            label,
            month,
            day,
            today: days_until == 0,
            days_until,
        }),
        _ => None,
    };
    let wishes = if birthday.as_ref().is_some_and(|birthday| birthday.today) {
        let (count, mine) = birthdays::wishes(character, viewer, today).await?;
        Some(Wishes { count, mine })
    } else {
        None
    };
    let is_oshi = viewer.is_some_and(|viewer| viewer.oshi_id == Some(character.id));

    Ok(Bonds {
        birthday,
        oshi_count: character.oshi_count,
        is_oshi,
        oshi_since: viewer
            .filter(|_| is_oshi)
            .and_then(|viewer| viewer.oshi_since)
            .map(|since| since.strftime("%B %Y").to_string()),
        wishes,
    })
}

/// The rest of the cast of the series the character is best known from.
pub async fn costars(character: &Character, appearances: &[Series]) -> laravel::Result<Vec<CharacterCard>> {
    Ok(match appearances.first() {
        Some(main) => cast(main.id, 12)
            .await?
            .into_iter()
            .filter(|other| other.slug != character.slug)
            .collect(),
        None => Vec::new(),
    })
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

/// Characters shown away from their series, each with the series they're best known from: two
/// queries for any number of characters.
pub async fn spotlights(characters: &[Character]) -> laravel::Result<Vec<CharacterSpotlight>> {
    let ids: Vec<i64> = characters.iter().map(|character| character.id).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let homes: Vec<(i64, i64)> = db::query!(
        "SELECT DISTINCT ON (character_id) character_id, series_id FROM character_series \
         WHERE character_id IN ({...ids}) ORDER BY character_id, series_id"
    )
    .select()
    .await?
    .iter()
    .map(|row| Ok((row.try_get::<i64>(0)?, row.try_get::<i64>(1)?)))
    .collect::<laravel::Result<_>>()?;
    let series = Series::query()
        .filter(Series::id.is_in(homes.iter().map(|(_, series)| *series).collect::<Vec<_>>()))
        .get()
        .await?;

    Ok(characters
        .iter()
        .map(|character| {
            let home = homes
                .iter()
                .find(|(id, _)| *id == character.id)
                .and_then(|(_, series_id)| series.iter().find(|series| series.id == *series_id));
            CharacterSpotlight {
                card: CharacterCard::from(character),
                series: home.map(SeriesBrief::from),
                birthday: birthdays::label(character),
                oshi_count: character.oshi_count,
            }
        })
        .collect())
}

/// A character and their bonds with one fan, as the app's 推し and birthday buttons answer.
#[derive(Clone, Debug, Serialize)]
pub struct CharacterWithBonds {
    pub character: CharacterCard,
    pub bonds: Bonds,
}

/// Reads the character and the fan again, so the answer shows what was just saved.
pub async fn with_bonds(user_id: i64, character_id: i64) -> laravel::Result<CharacterWithBonds> {
    let user = User::query().filter(User::id.eq(user_id)).first().await?;
    let character = Character::query()
        .filter(Character::id.eq(character_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(CharacterWithBonds {
        character: CharacterCard::from(&character),
        bonds: bonds(&character, user.as_ref(), birthdays::today()?).await?,
    })
}
