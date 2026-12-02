//! Character birthdays, as fans keep them: on the day in Japan, when the official accounts post
//! their birthday art, with a leap-day birthday kept on 28 February in other years. On the day,
//! a fan can wish the character a happy birthday, once a year.

use laravel::db;
use laravel::time::civil::{self, Date};

use crate::models::{Character, User};

/// Today's date in Japan.
pub fn today() -> laravel::Result<Date> {
    Ok(laravel::now().in_tz("Asia/Tokyo")?.date())
}

/// The day this year that the birthday falls on.
fn this_year(month: i16, day: i16, year: i16) -> Option<Date> {
    let (month, day) = (i8::try_from(month).ok()?, i8::try_from(day).ok()?);
    civil::Date::new(year, month, day)
        .or_else(|_| civil::Date::new(year, month, day - 1))
        .ok()
}

/// Whether today, in Japan, is the character's birthday.
pub fn is_today(character: &Character, today: Date) -> bool {
    days_until(character, today) == Some(0)
}

/// Days until the character's next birthday: 0 on the day, None when it isn't known.
pub fn days_until(character: &Character, today: Date) -> Option<i32> {
    days_until_birthday(character.birth_month?, character.birth_day?, today)
}

/// Days from `today` until the next `month`/`day`, keeping 29 February on the 28th in common years.
pub fn days_until_birthday(month: i16, day: i16, today: Date) -> Option<i32> {
    let mut next = this_year(month, day, today.year())?;
    if next < today {
        next = this_year(month, day, today.year() + 1)?;
    }
    Some(today.until(next).ok()?.get_days())
}

/// "7 December".
pub fn label(character: &Character) -> Option<String> {
    let (month, day) = (character.birth_month?, character.birth_day?);
    let date = civil::Date::new(2024, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()?;
    Some(date.strftime("%-d %B").to_string())
}

/// The characters whose birthday is today, those the most fans hold dearest first.
pub async fn born_today(today: Date, limit: i64) -> laravel::Result<Vec<Character>> {
    let (month, day) = (i16::from(today.month()), i16::from(today.day()));
    // On 28 February in a common year, the 29th's birthdays are kept too.
    let leap_day = month == 2 && day == 28 && !today.in_leap_year();
    let ids: Vec<i64> = db::query!(
        "SELECT id FROM characters \
         WHERE birth_month = {month} AND (birth_day = {day} OR ({leap_day} AND birth_day = 29)) \
         ORDER BY oshi_count DESC, series_count DESC, id LIMIT {limit}"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;

    let mut characters = Character::query()
        .filter(Character::id.is_in(ids.clone()))
        .get()
        .await?;
    characters.sort_by_key(|character| ids.iter().position(|id| *id == character.id));
    Ok(characters)
}

/// Records the fan's birthday wish. Only on the day: returns false any other day, and wishing
/// twice counts once.
pub async fn wish(user: &User, character: &Character, today: Date) -> laravel::Result<bool> {
    if !is_today(character, today) {
        return Ok(false);
    }
    let (character_id, user_id, year) = (character.id, user.id, today.year());

    db::transaction(async |_| {
        let wished = db::query!(
            "INSERT INTO birthday_wishes (character_id, year, user_id, created_at) \
             VALUES ({character_id}, {year}, {user_id}, now()) ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?
        .rows_affected()
            == 1;
        if wished {
            db::query!(
                "INSERT INTO birthday_wish_counts (character_id, year, wishes) VALUES ({character_id}, {year}, 1) \
                 ON CONFLICT (character_id, year) DO UPDATE SET wishes = birthday_wish_counts.wishes + 1"
            )
            .insert()
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(true)
}

/// How many fans have wished the character a happy birthday this year, and whether `user` has.
pub async fn wishes(character: &Character, user: Option<&User>, today: Date) -> laravel::Result<(i64, bool)> {
    let (character_id, year) = (character.id, today.year());
    let count =
        db::query!("SELECT wishes FROM birthday_wish_counts WHERE character_id = {character_id} AND year = {year}")
            .scalar::<i32>()
            .await?
            .map_or(0, i64::from);
    let mine = match user {
        Some(user) => {
            let user_id = user.id;
            db::query!(
                "SELECT EXISTS (SELECT 1 FROM birthday_wishes \
                 WHERE character_id = {character_id} AND year = {year} AND user_id = {user_id})"
            )
            .scalar::<bool>()
            .await?
            .unwrap_or(false)
        }
        None => false,
    };

    Ok((count, mine))
}
