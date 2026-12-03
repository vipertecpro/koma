//! Search across series, characters, fans and hashtags (docs/15).
//!
//! Each kind is one statement over its own indexes, never one statement with an `OR` across
//! kinds, so every statement keeps a plan that a cached, generic version can still use. Trigrams
//! find substrings, Japanese and typos; full text finds words in a synopsis ("dragons" finds
//! "dragon"). Nothing private is searched or returned: fans are found by name and handle only.

use laravel::db;
use laravel::db::sqlx::{Postgres, Row};
use serde::Serialize;

use crate::actions::blocks::Visibility;
use crate::http::resources::SeriesCard;
use crate::models::Series;
use crate::support::artwork;

/// Every title of a series in one lowercase string. Must match `series_search_text_index`.
macro_rules! series_text {
    () => {
        "lower(s.title || ' ' || coalesce(s.title_romaji, '') || ' ' || coalesce(s.title_native, ''))"
    };
}

/// A series' words for full text. Must match `series_search_words_index`.
macro_rules! series_words {
    () => {
        "(setweight(to_tsvector('english', s.title), 'A') \
          || setweight(to_tsvector('simple', coalesce(s.title_romaji, '')), 'A') \
          || setweight(to_tsvector('english', coalesce(s.synopsis, '')), 'C'))"
    };
}

/// A character's names in one lowercase string. Must match `characters_search_text_index`.
macro_rules! character_text {
    () => {
        "lower(c.name || ' ' || coalesce(c.name_native, ''))"
    };
}

/// Shortest query worth running: one letter matches half the catalogue and uses no index.
pub const MIN_CHARS: usize = 2;
/// Longest query kept; the rest is cut, not refused.
pub const MAX_CHARS: usize = 100;
/// How close a word must be to count as a typo of the query. pg_trgm's default, 0.6, misses one
/// slip in a short word ("narto" is 0.5 from "naruto"); 0.45 finds those and still ranks exact
/// and substring matches first.
const TYPO_THRESHOLD: &str = "0.45";

/// Results on a page of one kind.
pub const PAGE: i64 = 20;
/// Deepest page: past 200 results, a better query is the way on.
pub const MAX_PAGE: i64 = 10;

/// What a fan can narrow a search to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    All,
    Series,
    Characters,
    Fans,
    Tags,
}

impl Kind {
    /// An unknown value searches everything rather than failing.
    pub fn parse(value: &str) -> Kind {
        match value {
            "series" => Kind::Series,
            "characters" => Kind::Characters,
            "fans" => Kind::Fans,
            "tags" => Kind::Tags,
            _ => Kind::All,
        }
    }
}

/// The query as searched: trimmed, spaces collapsed, lowercase, at most `MAX_CHARS` characters.
/// `None` when it's too short to search.
pub fn normalize(q: &str) -> Option<String> {
    let q: String = q.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let q: String = q.chars().take(MAX_CHARS).collect();
    (q.chars().count() >= MIN_CHARS).then_some(q)
}

/// `%`, `_` and `\` mean themselves.
fn escape(q: &str) -> String {
    q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// A character in results, with the series they're best known from.
#[derive(Clone, Debug, Serialize)]
pub struct CharacterHit {
    pub slug: String,
    pub name: String,
    pub name_native: Option<String>,
    pub image_url: Option<String>,
    pub series: Option<String>,
}

/// A fan in results: only what their public profile shows.
#[derive(Clone, Debug, Serialize)]
pub struct FanHit {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub verified: bool,
    pub followers_count: i64,
}

#[derive(db::FromRow)]
struct FanRow {
    name: String,
    handle: String,
    avatar_path: Option<String>,
    verified: bool,
    followers_count: i64,
}

/// A hashtag in results.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct TagHit {
    pub name: String,
    pub posts_count: i32,
}

/// One kind's results, and whether there are more past them.
#[derive(Clone, Debug, Serialize)]
pub struct Group<T> {
    pub items: Vec<T>,
    pub more: bool,
}

impl<T> Group<T> {
    fn empty() -> Self {
        Group {
            items: Vec::new(),
            more: false,
        }
    }

    /// `rows` was asked for one more than `take`; the extra one only says there are more.
    fn of(mut rows: Vec<T>, take: i64) -> Self {
        let more = rows.len() as i64 > take;
        rows.truncate(take as usize);
        Group { items: rows, more }
    }
}

/// Everything a search answers with.
#[derive(Clone, Debug, Serialize)]
pub struct Results {
    pub q: String,
    pub kind: Kind,
    pub page: i64,
    pub series: Group<SeriesCard>,
    pub characters: Group<CharacterHit>,
    pub fans: Group<FanHit>,
    pub tags: Group<TagHit>,
}

/// How many of each kind "All" and the header's quick search show.
#[derive(Clone, Copy)]
pub struct Sizes {
    pub series: i64,
    pub characters: i64,
    pub fans: i64,
    pub tags: i64,
}

/// "All" on the search page: a taste of each kind, with a way to see the rest.
pub const ALL: Sizes = Sizes {
    series: 6,
    characters: 6,
    fans: 4,
    tags: 8,
};
/// The header's quick search.
pub const QUICK: Sizes = Sizes {
    series: 5,
    characters: 3,
    fans: 3,
    tags: 3,
};

/// Searches as `viewer`. `page` counts from 1 and only applies to one kind; "All" is always its
/// first page. Fans a block stands between and the viewer are never found (track B); a mute
/// doesn't hide anyone the viewer looks up by name.
pub async fn run(raw: &str, kind: Kind, page: i64, sizes: Sizes, viewer: Option<i64>) -> laravel::Result<Results> {
    let page = if kind == Kind::All { 1 } else { page.clamp(1, MAX_PAGE) };
    let mut results = Results {
        q: raw.trim().chars().take(MAX_CHARS).collect(),
        kind,
        page,
        series: Group::empty(),
        characters: Group::empty(),
        fans: Group::empty(),
        tags: Group::empty(),
    };
    let Some(q) = normalize(raw) else {
        return Ok(results);
    };
    let visibility = match matches!(kind, Kind::All | Kind::Fans) {
        true => Visibility::of(viewer).await?,
        false => Visibility::none(),
    };
    let hidden = visibility.everywhere();

    // "All" shows a few of each; one kind shows a page of twenty.
    let window = |size: i64| {
        if kind == Kind::All {
            (size, 0)
        } else {
            (PAGE, (page - 1) * PAGE)
        }
    };

    // One read-only transaction, so the looser typo threshold below applies to these statements
    // and to no other request that later borrows the connection.
    let found = db::transaction(async |_| {
        db::query!("SELECT set_config('pg_trgm.word_similarity_threshold', {TYPO_THRESHOLD}, true)")
            .select()
            .await?;

        let mut found = (Group::empty(), Group::empty(), Group::empty(), Group::empty());
        if matches!(kind, Kind::All | Kind::Series) {
            let (take, skip) = window(sizes.series);
            found.0 = Group::of(series(&q, take + 1, skip).await?, take);
        }
        if matches!(kind, Kind::All | Kind::Characters) {
            let (take, skip) = window(sizes.characters);
            found.1 = Group::of(characters(&q, take + 1, skip).await?, take);
        }
        if matches!(kind, Kind::All | Kind::Fans) {
            let (take, skip) = window(sizes.fans);
            found.2 = Group::of(fans(&q, take + 1, skip, hidden).await?, take);
        }
        if matches!(kind, Kind::All | Kind::Tags) {
            let (take, skip) = window(sizes.tags);
            found.3 = Group::of(tags(&q, take + 1, skip).await?, take);
        }
        Ok(found)
    })
    .await?;
    (results.series, results.characters, results.fans, results.tags) = found;

    Ok(results)
}

/// Series whose titles contain the query, are close to it, or whose words match it. Exact titles
/// first, then titles that start with it, then the rest by how close they are and how watched.
/// `$1` the query, `$2` and `$3` it as a contains and a starts-with pattern, `$4` `$5` the window.
pub const SERIES: &str = concat!(
    "SELECT s.id FROM series s WHERE ",
    series_text!(),
    " LIKE $2 OR $1 <% ",
    series_text!(),
    " OR ",
    series_words!(),
    " @@ websearch_to_tsquery('english', $1) \
     ORDER BY CASE \
       WHEN lower(s.title) = $1 OR lower(coalesce(s.title_romaji, '')) = $1 \
         OR lower(coalesce(s.title_native, '')) = $1 THEN 0 \
       WHEN lower(s.title) LIKE $3 OR lower(coalesce(s.title_romaji, '')) LIKE $3 \
         OR lower(coalesce(s.title_native, '')) LIKE $3 THEN 1 \
       WHEN ",
    series_text!(),
    " LIKE $2 THEN 2 ELSE 3 END, word_similarity($1, ",
    series_text!(),
    ") DESC, s.watchers_count DESC, s.id LIMIT $4 OFFSET $5"
);

async fn series(q: &str, limit: i64, offset: i64) -> laravel::Result<Vec<SeriesCard>> {
    let ids: Vec<i64> = db::default_connection_for::<Postgres>()?
        .query(SERIES)
        .bind(q.to_owned())
        .bind(format!("%{}%", escape(q)))
        .bind(format!("{}%", escape(q)))
        .bind(limit)
        .bind(offset)
        .select()
        .await?
        .iter()
        .map(|row| Row::try_get::<i64, _>(row, 0))
        .collect::<Result<_, _>>()?;

    in_order(ids).await
}

/// The series with these ids, as cards, in the order given.
async fn in_order(ids: Vec<i64>) -> laravel::Result<Vec<SeriesCard>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let found = Series::query().filter(Series::id.is_in(ids.clone())).get().await?;
    Ok(ids
        .iter()
        .filter_map(|id| found.iter().find(|series| series.id == *id))
        .map(SeriesCard::from)
        .collect())
}

/// Characters by name or native name, with the most-watched series they appear in. Placeholders
/// as for `SERIES`.
pub const CHARACTERS: &str = concat!(
    "SELECT c.slug, c.name, c.name_native, c.image_url, home.title AS series \
     FROM characters c \
     LEFT JOIN LATERAL ( \
       SELECT s.title FROM character_series cs JOIN series s ON s.id = cs.series_id \
       WHERE cs.character_id = c.id ORDER BY s.watchers_count DESC, s.id LIMIT 1) home ON true \
     WHERE ",
    character_text!(),
    " LIKE $2 OR $1 <% ",
    character_text!(),
    " ORDER BY CASE \
       WHEN lower(c.name) = $1 OR lower(coalesce(c.name_native, '')) = $1 THEN 0 \
       WHEN lower(c.name) LIKE $3 OR lower(coalesce(c.name_native, '')) LIKE $3 THEN 1 \
       WHEN ",
    character_text!(),
    " LIKE $2 THEN 2 ELSE 3 END, word_similarity($1, ",
    character_text!(),
    ") DESC, c.oshi_count DESC, c.id LIMIT $4 OFFSET $5"
);

async fn characters(q: &str, limit: i64, offset: i64) -> laravel::Result<Vec<CharacterHit>> {
    let rows = db::default_connection_for::<Postgres>()?
        .query(CHARACTERS)
        .bind(q.to_owned())
        .bind(format!("%{}%", escape(q)))
        .bind(format!("{}%", escape(q)))
        .bind(limit)
        .bind(offset)
        .select()
        .await?;

    Ok(rows
        .iter()
        .map(|row| -> Result<CharacterHit, db::sqlx::Error> {
            Ok(CharacterHit {
                slug: row.try_get("slug")?,
                name: row.try_get("name")?,
                name_native: row.try_get("name_native")?,
                image_url: artwork::url(&row.try_get("image_url")?),
                series: row.try_get("series")?,
            })
        })
        .collect::<Result<_, _>>()?)
}

/// `LIKE` patterns for fans and tags. Two characters give pg_trgm no whole trigram inside a word,
/// so `%ab%` would read every row of a table that grows with sign-ups; under three characters
/// both patterns are a prefix, which the trigram index can serve (Fable review, finding 1).
fn patterns(q: &str) -> (String, String) {
    let prefix = format!("{}%", escape(q));
    let contains = if q.chars().count() < 3 {
        prefix.clone()
    } else {
        format!("%{}%", escape(q))
    };
    (contains, prefix)
}

/// Fans by name or handle (`@` optional). Banned fans, fans still signing up and fans in `hidden`
/// (a block either way) aren't found; e-mail addresses are never searched.
async fn fans(q: &str, limit: i64, offset: i64, hidden: &str) -> laravel::Result<Vec<FanHit>> {
    let q = q.trim_start_matches(['@', '＠']);
    if q.chars().count() < MIN_CHARS {
        return Ok(Vec::new());
    }
    let (contains, prefix) = patterns(q);
    let rows = db::query!(
        "SELECT u.name, u.handle, u.avatar_path, u.verified_at IS NOT NULL AS verified, u.followers_count \
         FROM users u \
         WHERE (lower(u.name) LIKE {contains} OR u.handle LIKE {contains}) \
           AND u.banned_at IS NULL AND u.onboarded_at IS NOT NULL \
           AND u.id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
         ORDER BY CASE WHEN u.handle = {q} THEN 0 \
                       WHEN u.handle LIKE {prefix} OR lower(u.name) LIKE {prefix} THEN 1 ELSE 2 END, \
                  u.followers_count DESC, u.id \
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<FanRow>()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| FanHit {
            name: row.name,
            handle: row.handle,
            avatar_url: row.avatar_path.map(|path| format!("/storage/{path}")),
            verified: row.verified,
            followers_count: row.followers_count,
        })
        .collect())
}

/// Hashtags in use and not hidden (`#` optional): exact name first, then by how much they're used.
async fn tags(q: &str, limit: i64, offset: i64) -> laravel::Result<Vec<TagHit>> {
    let q = q.trim_start_matches(['#', '＃']);
    if q.chars().count() < MIN_CHARS {
        return Ok(Vec::new());
    }
    let (contains, prefix) = patterns(q);
    db::query!(
        "SELECT h.name, h.posts_count FROM hashtags h \
         WHERE h.name LIKE {contains} AND h.hidden_at IS NULL AND h.posts_count > 0 \
           AND EXISTS (SELECT 1 FROM post_hashtags ph JOIN posts p ON p.id = ph.post_id \
             AND p.removed_at IS NULL AND p.club_id IS NULL JOIN users u ON u.id = p.user_id AND u.banned_at IS NULL \
             WHERE ph.hashtag_id = h.id) \
         ORDER BY h.name = {q} DESC, h.name LIKE {prefix} DESC, h.posts_count DESC, h.name \
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<TagHit>()
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_tidied_or_dropped() {
        assert_eq!(normalize("  Spirited   Away "), Some("spirited away".to_owned()));
        assert_eq!(normalize("進撃"), Some("進撃".to_owned()));
        assert_eq!(normalize("a"), None);
        assert_eq!(normalize("   "), None);
        assert_eq!(normalize(&"x".repeat(150)).map(|q| q.chars().count()), Some(MAX_CHARS));
    }

    #[test]
    fn wildcards_mean_themselves() {
        assert_eq!(escape("100%_\\"), "100\\%\\_\\\\");
    }

    #[test]
    fn unknown_kinds_search_everything() {
        assert_eq!(Kind::parse("fans"), Kind::Fans);
        assert_eq!(Kind::parse("posts"), Kind::All);
    }
}
