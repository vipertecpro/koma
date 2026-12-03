//! `/explore`: what fans are talking about this week (docs/15).
//!
//! The page is the same for everyone, so it's computed at most once every five minutes and kept
//! in the cache. Counting a week of posts is the expensive part; a cached answer costs one read.

use laravel::cache;
use laravel::db;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::http::resources::CharacterCard;
use crate::http::resources::SeriesCard;
use crate::models::{Character, Series};

/// How far back "this week" looks.
pub const DAYS: i32 = 7;

const KEY: &str = "explore:v1";

/// A hashtag and how many visible posts used it this week.
#[derive(Clone, Debug, Serialize, Deserialize, db::FromRow)]
pub struct TrendingTag {
    pub name: String,
    pub posts: i64,
}

/// A series and how many fans posted about it this week.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActiveSeries {
    pub series: SeriesCard,
    pub posts: i64,
    pub fans: i64,
}

/// A character many fans hold as their 推し.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LovedCharacter {
    pub character: CharacterCard,
    pub fans: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Explore {
    pub trending: Vec<TrendingTag>,
    pub active: Vec<ActiveSeries>,
    pub loved: Vec<LovedCharacter>,
}

#[derive(db::FromRow)]
struct Activity {
    series_id: i64,
    posts: i64,
    fans: i64,
}

/// The page, from the cache when it's there.
pub async fn get() -> laravel::Result<Explore> {
    cache::remember(KEY, 5.minutes(), async || compute().await).await
}

/// Forgets the cached page, for tests and after a moderator hides a tag.
pub async fn forget() -> laravel::Result<()> {
    cache::forget(KEY).await?;
    Ok(())
}

async fn compute() -> laravel::Result<Explore> {
    let days = DAYS;

    // Tags on visible posts by fans who aren't banned; hidden tags never trend. Track C: nothing
    // written in a club counts here, and nothing on a suspended page.
    let trending = db::query!(
        "SELECT h.name, count(*) AS posts FROM post_hashtags ph \
         JOIN hashtags h ON h.id = ph.hashtag_id AND h.hidden_at IS NULL \
         JOIN posts p ON p.id = ph.post_id AND p.removed_at IS NULL AND p.club_id IS NULL \
         WHERE ph.created_at > now() - make_interval(days => {days}) \
           AND NOT EXISTS (SELECT 1 FROM users b WHERE b.id = p.user_id AND b.banned_at IS NOT NULL) \
           AND NOT EXISTS (SELECT 1 FROM pages pg WHERE pg.id = p.page_id AND pg.suspended_at IS NOT NULL) \
         GROUP BY h.name ORDER BY posts DESC, h.name LIMIT 12"
    )
    .select_as::<TrendingTag>()
    .await?;

    // Ranked by how many different fans posted, so one busy fan can't carry a series.
    let activity = db::query!(
        "SELECT p.series_id, count(*) AS posts, count(DISTINCT p.user_id) AS fans FROM posts p \
         WHERE p.removed_at IS NULL AND p.series_id IS NOT NULL AND p.club_id IS NULL \
           AND p.created_at > now() - make_interval(days => {days}) \
           AND NOT EXISTS (SELECT 1 FROM users b WHERE b.id = p.user_id AND b.banned_at IS NOT NULL) \
         GROUP BY p.series_id ORDER BY fans DESC, posts DESC, p.series_id LIMIT 8"
    )
    .select_as::<Activity>()
    .await?;

    let ids: Vec<i64> = activity.iter().map(|row| row.series_id).collect();
    let found = if ids.is_empty() {
        Vec::new()
    } else {
        Series::query().filter(Series::id.is_in(ids)).get().await?
    };
    let active = activity
        .iter()
        .filter_map(|row| {
            found
                .iter()
                .find(|series| series.id == row.series_id)
                .map(|series| ActiveSeries {
                    series: SeriesCard::from(series),
                    posts: row.posts,
                    fans: row.fans,
                })
        })
        .collect();

    let loved_ids: Vec<i64> =
        db::query!("SELECT id FROM characters WHERE oshi_count > 0 ORDER BY oshi_count DESC, id LIMIT 8")
            .select_as::<i64>()
            .await?;
    let characters = if loved_ids.is_empty() {
        Vec::new()
    } else {
        Character::query()
            .filter(Character::id.is_in(loved_ids.clone()))
            .get()
            .await?
    };
    let loved = loved_ids
        .iter()
        .filter_map(|id| characters.iter().find(|character| character.id == *id))
        .map(|character| LovedCharacter {
            character: CharacterCard::from(character),
            fans: character.oshi_count,
        })
        .collect();

    Ok(Explore {
        trending,
        active,
        loved,
    })
}
