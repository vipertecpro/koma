//! The home feed: a fan's own posts, the posts of fans they follow and posts about the series on
//! their watchlist, newest first. It is a pull with nothing stored: one statement asks each source
//! for its newest posts older than the cursor and keeps the newest of those, so there is no copy
//! to keep in step when someone posts, follows, unfollows, is banned or has a post removed
//! (docs/12).

use std::time::Instant;

use laravel::db::{self, sqlx::Postgres};
use serde::Serialize;

use crate::actions::posts::{self, Cover, Feed, PAGE, Reader};
use crate::models::User;

/// How many follows and watchlist entries one request reads at most. Nobody in the seed is near
/// either; they bound what an account built to be expensive can cost (about 8 ms).
pub const MAX_FOLLOWS: i64 = 2_000;
pub const MAX_SERIES: i64 = 500;

/// Who may appear in a feed: not banned, no block either way with the reader (`$1`), and not
/// muted by them (track B). Written once and spliced into each branch, inside its `LATERAL` and
/// before its `LIMIT`: applied afterwards, one hidden author's newer posts could use up a series'
/// slots, and everyone else's older posts there would be skipped for good once the cursor moved
/// past them. Each probe is one primary-key or index lookup.
macro_rules! visible_author {
    () => {
        "NOT EXISTS (SELECT 1 FROM users b WHERE b.id = posts.user_id AND b.banned_at IS NOT NULL) \
         AND NOT EXISTS (SELECT 1 FROM blocks k WHERE k.blocker_id = $1 AND k.blocked_id = posts.user_id) \
         AND NOT EXISTS (SELECT 1 FROM blocks k WHERE k.blocker_id = posts.user_id AND k.blocked_id = $1) \
         AND NOT EXISTS (SELECT 1 FROM mutes m WHERE m.muter_id = $1 AND m.muted_id = posts.user_id)"
    };
}

/// The feed's id statement. `$1` the reader, `$2` the cursor (exclusive), `$3` how many ids.
///
/// Posts written in a club or as a page stay where they were written (track C): a club's in the
/// club, where its members read them, and a page's on the page. A followed fan's page post here
/// would tell their followers who manages the page.
///
/// Three branches, one per way in, each reading one index in id order; no `OR`, so one cached
/// plan serves every reader and every page. `GROUP BY id` keeps a post that arrives two ways once.
pub const IDS: &str = concat!(
    "SELECT id FROM ( \
       SELECT p.id FROM (SELECT followee_id FROM follows WHERE follower_id = $1 LIMIT 2000) f \
       CROSS JOIN LATERAL ( \
         SELECT id FROM posts \
         WHERE user_id = f.followee_id AND removed_at IS NULL AND club_id IS NULL AND page_id IS NULL \
           AND id < $2 AND ",
    visible_author!(),
    " ORDER BY id DESC LIMIT $3) p \
       UNION ALL \
       SELECT p.id FROM (SELECT series_id FROM watchlist_entries \
                         WHERE user_id = $1 AND status <> 'dropped' \
                         ORDER BY updated_at DESC LIMIT 500) w \
       CROSS JOIN LATERAL ( \
         SELECT id FROM posts \
         WHERE series_id = w.series_id AND removed_at IS NULL AND club_id IS NULL AND page_id IS NULL \
           AND id < $2 AND ",
    visible_author!(),
    " ORDER BY id DESC LIMIT $3) p \
       UNION ALL \
       SELECT own.id FROM (SELECT id FROM posts \
                           WHERE user_id = $1 AND removed_at IS NULL AND club_id IS NULL AND page_id IS NULL \
                             AND id < $2 \
                           ORDER BY id DESC LIMIT $3) own \
     ) c GROUP BY id ORDER BY id DESC LIMIT $3"
);

/// The visible-author fragment, for the test that pins it inside both branches.
pub const VISIBLE_AUTHOR: &str = visible_author!();

/// Up to `limit` ids of posts in `reader_id`'s feed older than `before`, newest first.
pub async fn ids(reader_id: i64, before: i64, limit: i64) -> laravel::Result<Vec<i64>> {
    let rows = db::default_connection_for::<Postgres>()?
        .query(IDS)
        .bind(reader_id)
        .bind(before)
        .bind(limit)
        .select()
        .await?;

    Ok(rows
        .iter()
        .map(|row| db::sqlx::Row::try_get::<i64, _>(row, 0))
        .collect::<Result<_, _>>()?)
}

/// One page of a fan's home feed. A cursor of zero or less is an empty page; none is the first.
pub async fn page(reader: &User, before: Option<i64>) -> laravel::Result<Feed> {
    let before = before.unwrap_or(i64::MAX);
    if before <= 0 {
        return Ok(Feed {
            posts: Vec::new(),
            next: None,
        });
    }

    let ids = ids(reader.id, before, PAGE + 1).await?;
    // Staff reading their own home are fans like anyone else: it never shows what The Desk would.
    // The ids are already filtered for blocks and mutes (`visible_author!`).
    posts::feed(ids, Reader::Fan(Some(reader.id)), Cover::UnseenEpisodes, "").await
}

/// How many posts reached a fan's feed after the one with id `since`, for an app that asks when it
/// comes to the front. The newest page's ids only: no text, no hydrating, the same cached plan.
#[derive(Debug, Serialize)]
pub struct Fresh {
    /// Capped at a page; `more` says there are more than that.
    pub count: i64,
    pub more: bool,
    pub newest: Option<i64>,
}

pub async fn fresh(reader: &User, since: i64) -> laravel::Result<Fresh> {
    let ids = ids(reader.id, i64::MAX, PAGE + 1).await?;
    let newer = ids.iter().filter(|id| **id > since).count() as i64;

    Ok(Fresh {
        count: newer.min(PAGE),
        more: newer > PAGE,
        newest: ids.first().copied(),
    })
}

/// What The Desk shows about a fan's feed: counts and one timing, never what is in it.
#[derive(Debug, Serialize)]
pub struct Health {
    pub following: i64,
    pub following_capped: bool,
    pub watching: i64,
    pub watching_capped: bool,
    pub dropped: i64,
    pub posts_7d: i64,
    pub newest_at: Option<String>,
    pub query_ms: f64,
}

#[derive(db::FromRow)]
struct Lists {
    following: i64,
    watching: i64,
    dropped: i64,
}

/// Answers "my feed is empty" and "my home is slow" for staff, by running the feed's own
/// statement as the fan without reading a single post.
pub async fn health(person: &User) -> laravel::Result<Health> {
    let id = person.id;
    let lists = db::query!(
        "SELECT (SELECT count(*) FROM follows WHERE follower_id = {id}) AS following, \
                (SELECT count(*) FROM watchlist_entries WHERE user_id = {id} AND status <> 'dropped') AS watching, \
                (SELECT count(*) FROM watchlist_entries WHERE user_id = {id} AND status = 'dropped') AS dropped"
    )
    .select_one_as::<Lists>()
    .await?
    .unwrap_or(Lists {
        following: 0,
        watching: 0,
        dropped: 0,
    });

    let started = Instant::now();
    let first = ids(id, i64::MAX, PAGE + 1).await?;
    let query_ms = started.elapsed().as_secs_f64() * 1000.0;

    // The same statement with a larger page, then the ids that are less than a week old.
    let recent = ids(id, i64::MAX, 1_000).await?;
    #[derive(db::FromRow)]
    struct Recent {
        posts_7d: i64,
        newest_at: Option<laravel::time::Timestamp>,
    }
    let list = recent.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let newest = first.first().copied().unwrap_or(0);
    let recent = db::query!(
        "SELECT count(*) FILTER (WHERE created_at > now() - interval '7 days') AS posts_7d, \
                (SELECT created_at FROM posts WHERE id = {newest}) AS newest_at \
         FROM posts WHERE id = ANY(string_to_array({list}, ',')::bigint[])"
    )
    .select_one_as::<Recent>()
    .await?;

    Ok(Health {
        following: lists.following,
        following_capped: lists.following > MAX_FOLLOWS,
        watching: lists.watching,
        watching_capped: lists.watching > MAX_SERIES,
        dropped: lists.dropped,
        posts_7d: recent.as_ref().map_or(0, |recent| recent.posts_7d),
        newest_at: recent
            .and_then(|recent| recent.newest_at)
            .map(|at| at.strftime("%-d %b %Y, %H:%M UTC").to_string()),
        query_ms: (query_ms * 100.0).round() / 100.0,
    })
}
