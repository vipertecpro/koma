//! Hashtags: found in a post's text when it's published, kept lowercase, and listed on their
//! own page through the same shield as the home feed. Staff hide abusive ones; a hidden tag keeps
//! its posts but has no page and never trends (docs/13).
//!
//! `resources/js/lib/hashtags.ts` reads text the same way, so the website links exactly the tags
//! the server stored. Change both together.

use laravel::db;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::actions::blocks::Visibility;
use crate::actions::posts::{self, Cover, Feed, PAGE, Reader};
use crate::models::User;

pub const MAX_LENGTH: usize = 50;
pub const MAX_PER_POST: usize = 10;

/// The tags in a post's text, lowercase, first ten distinct, in order of appearance.
///
/// A tag is `#` or `＃` followed by letters, digits and `_`, with at least one letter: `#1` is a
/// number, not a tag. The `#` must start the text or follow something that isn't part of a word,
/// so `C#`, `&#39;` and `第2話#3` aren't tags, and nothing inside a web address is one. A run of
/// more than 50 characters isn't a tag at all, rather than a cut-off one.
pub fn parse(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tags: Vec<String> = Vec::new();
    let mut at = 0;

    while at < chars.len() && tags.len() < MAX_PER_POST {
        let url = url_length(&chars[at..]);
        if url > 0 {
            at += url;
            continue;
        }

        let opens = matches!(chars[at], '#' | '＃') && (at == 0 || !joins(chars[at - 1]));
        if !opens {
            at += 1;
            continue;
        }

        let start = at + 1;
        let end = start + chars[start..].iter().take_while(|c| is_tag_char(**c)).count();
        let name: String = chars[start..end].iter().collect::<String>().to_lowercase();
        if (1..=MAX_LENGTH).contains(&name.chars().count())
            && name.chars().any(char::is_alphabetic)
            && !tags.contains(&name)
        {
            tags.push(name);
        }
        at = end.max(at + 1);
    }

    tags
}

/// A tag as it would be looked up from an address such as `/tags/Frieren`: lowercase, and only
/// if it could have come from `parse`.
pub fn normalise(tag: &str) -> Option<String> {
    let name = tag.trim_start_matches(['#', '＃']).to_lowercase();
    let length = name.chars().count();
    let valid =
        (1..=MAX_LENGTH).contains(&length) && name.chars().all(is_tag_char) && name.chars().any(char::is_alphabetic);

    valid.then_some(name)
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn joins(c: char) -> bool {
    is_tag_char(c) || c == '&'
}

/// How many characters of a web address start here: the same rule as the website's link finder,
/// which stops before trailing punctuation.
pub(crate) fn url_length(rest: &[char]) -> usize {
    let starts = |prefix: &str| rest.len() >= prefix.len() && prefix.chars().zip(rest).all(|(a, b)| a == *b);
    let scheme = match (starts("https://"), starts("http://")) {
        (true, _) => 8,
        (false, true) => 7,
        _ => return 0,
    };
    let mut end = scheme
        + rest[scheme..]
            .iter()
            .take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '"' | '\''))
            .count();
    while end > scheme && matches!(rest[end - 1], '.' | ',' | ':' | ';' | '!' | '?' | ')' | ']') {
        end -= 1;
    }

    // Like the website's pattern, an address needs two characters after the scheme.
    match end >= scheme + 2 {
        true => end,
        false => 0,
    }
}

/// Stores a new post's tags. Runs inside the publish transaction. Tags are taken in name order, so
/// two posts sharing tags lock their rows in the same order and never deadlock. A post the rules
/// hold (track B) isn't `counted` yet: it's down until a moderator lets it up, and `restore`
/// counts it then.
pub async fn attach(post_id: i64, names: &[String], counted: bool) -> laravel::Result<()> {
    if names.is_empty() {
        return Ok(());
    }

    // Tags contain only letters, digits and `_`, so a comma can't occur inside one.
    let (list, by) = (names.join(","), counted as i32);
    db::query!(
        "WITH tags AS ( \
           INSERT INTO hashtags (name, posts_count, last_used_at, created_at) \
           SELECT name, {by}, now(), now() FROM unnest(string_to_array({list}, ',')) AS name ORDER BY name \
           ON CONFLICT (name) DO UPDATE SET posts_count = hashtags.posts_count + {by}, last_used_at = now() \
           RETURNING id) \
         INSERT INTO post_hashtags (hashtag_id, post_id, created_at) SELECT id, {post_id}, now() FROM tags"
    )
    .statement()
    .await?;

    Ok(())
}

/// Moves a post's tags' counts by `by` when the post is deleted (-1), removed (-1) or restored
/// (+1). A tag counts the posts with it that staff haven't removed. Locks in name order, as
/// `attach` does.
pub async fn adjust(post_id: i64, by: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE hashtags h SET posts_count = greatest(h.posts_count + {by}, 0) \
         FROM (SELECT t.id FROM hashtags t JOIN post_hashtags ph ON ph.hashtag_id = t.id \
               WHERE ph.post_id = {post_id} ORDER BY t.name FOR UPDATE OF t) locked \
         WHERE h.id = locked.id"
    )
    .update()
    .await?;

    Ok(())
}

/// What `posts_count` means, in SQL, for `koma:recount`.
pub const RECOUNT: &str = "UPDATE hashtags h SET posts_count = c.n FROM ( \
         SELECT t.id, (count(p.id) FILTER (WHERE p.removed_at IS NULL))::int AS n FROM hashtags t \
         LEFT JOIN post_hashtags ph ON ph.hashtag_id = t.id \
         LEFT JOIN posts p ON p.id = ph.post_id \
         GROUP BY t.id) c \
     WHERE h.id = c.id AND h.posts_count <> c.n";

/// A tag as its page and the app show it.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct Tag {
    #[serde(skip)]
    pub id: i64,
    pub name: String,
    pub posts_count: i32,
}

/// The tag, unless it doesn't exist or staff have hidden it: both look the same from outside.
pub async fn find(name: &str) -> laravel::Result<Option<Tag>> {
    Ok(
        db::query!("SELECT id, name, posts_count FROM hashtags WHERE name = {name} AND hidden_at IS NULL")
            .select_as::<Tag>()
            .await?
            .into_iter()
            .next(),
    )
}

/// A page of the tag's posts, newest first. Removed posts and hidden authors (banned, a block
/// either way or muted, track B) are skipped before the LIMIT, as in the home feed, so a run of
/// them never leaves a page short or ends it early. The tag page brings strangers' posts to you
/// unasked, so it covers as the home feed does.
///
/// Track C: a club's posts are never tagged (`posts::publish`), and are left out here as well. A
/// page's posts are, and a block or mute of the fan who wrote one doesn't hide it: that would say
/// who manages the page.
pub async fn posts(tag: &Tag, reader: Reader, before: Option<i64>) -> laravel::Result<Feed> {
    let (tag_id, before, limit) = (tag.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let visibility = Visibility::of(reader.viewer()).await?;
    let hidden = visibility.in_lists();
    let ids = db::query!(
        "SELECT ph.post_id FROM post_hashtags ph JOIN posts ON posts.id = ph.post_id \
         WHERE ph.hashtag_id = {tag_id} AND ph.post_id < {before} AND posts.removed_at IS NULL \
         AND posts.club_id IS NULL \
         AND NOT EXISTS (SELECT 1 FROM users b WHERE b.id = posts.user_id AND b.banned_at IS NOT NULL) \
         AND (posts.page_id IS NOT NULL OR posts.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
         AND (posts.page_id IS NULL OR EXISTS (SELECT 1 FROM pages pg WHERE pg.id = posts.page_id \
              AND pg.suspended_at IS NULL)) \
         ORDER BY ph.post_id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    posts::feed(ids, reader, Cover::UnseenEpisodes, hidden).await
}

/// A tag as The Desk lists it.
#[derive(Clone, Debug, Serialize)]
pub struct DeskTag {
    pub id: i64,
    pub name: String,
    pub posts_count: i32,
    pub last_used_at: Option<String>,
    pub hidden: Option<Hiding>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hiding {
    pub at: String,
    pub by: Option<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskTags {
    pub tags: Vec<DeskTag>,
    pub next: Option<i64>,
}

#[derive(db::FromRow)]
struct DeskRow {
    id: i64,
    name: String,
    posts_count: i32,
    last_used_at: Option<Timestamp>,
    hidden_at: Option<Timestamp>,
    hidden_by: Option<String>,
    hidden_reason: Option<String>,
}

/// The Desk's list, newest first: every tag, or only hidden ones, optionally those starting with
/// `prefix`. The prefix is a byte range on the "C"-collated name, not a LIKE, so the cached
/// generic plan still reads the unique index rather than every tag.
pub async fn for_desk(prefix: &str, hidden: bool, before: Option<i64>) -> laravel::Result<DeskTags> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let low = prefix.to_lowercase();
    let high = format!("{low}\u{10FFFF}");
    let rows = db::query!(
        "SELECT h.id, h.name, h.posts_count, h.last_used_at, h.hidden_at, u.handle AS hidden_by, h.hidden_reason \
         FROM hashtags h LEFT JOIN users u ON u.id = h.hidden_by \
         WHERE h.id < {before} AND h.name >= {low} AND h.name < {high} \
         AND (h.hidden_at IS NOT NULL OR NOT {hidden}) \
         ORDER BY h.id DESC LIMIT {limit}"
    )
    .select_as::<DeskRow>()
    .await?;

    let next = (rows.len() as i64 > PAGE).then(|| rows[PAGE as usize - 1].id);
    let tags = rows
        .into_iter()
        .take(PAGE as usize)
        .map(|row| DeskTag {
            id: row.id,
            name: row.name,
            posts_count: row.posts_count,
            last_used_at: row.last_used_at.map(iso),
            hidden: row.hidden_at.map(|at| Hiding {
                at: iso(at),
                by: row.hidden_by,
                reason: row.hidden_reason,
            }),
        })
        .collect();

    Ok(DeskTags { tags, next })
}

/// Hides a tag. False when it already was. The caller writes the audit entry in the same
/// transaction.
pub async fn hide(staff: &User, tag_id: i64, reason: &str) -> laravel::Result<bool> {
    let staff_id = staff.id;
    let changed = db::query!(
        "UPDATE hashtags SET hidden_at = now(), hidden_by = {staff_id}, hidden_reason = {reason} \
         WHERE id = {tag_id} AND hidden_at IS NULL"
    )
    .update()
    .await?;

    Ok(changed == 1)
}

pub async fn unhide(tag_id: i64) -> laravel::Result<bool> {
    let changed = db::query!(
        "UPDATE hashtags SET hidden_at = NULL, hidden_by = NULL, hidden_reason = NULL \
         WHERE id = {tag_id} AND hidden_at IS NOT NULL"
    )
    .update()
    .await?;

    Ok(changed == 1)
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_found_where_people_write_them() {
        assert_eq!(parse("Watching #Frieren tonight #frieren"), ["frieren"]);
        assert_eq!(parse("＃呪術廻戦 最高"), ["呪術廻戦"]);
        assert_eq!(parse("(#tag) and #snake_case."), ["tag", "snake_case"]);
        assert_eq!(parse("「#推しの子」"), ["推しの子"]);
    }

    #[test]
    fn what_looks_like_a_tag_but_isnt() {
        assert!(parse("C# and &#39; and #1 and #_").is_empty());
        assert!(
            parse("今日の#tag").is_empty(),
            "a # glued to a word is part of the word"
        );
        assert!(parse("https://example.com/#/route and http://x.y/a#b").is_empty());
        assert!(parse(&format!("#{}", "a".repeat(51))).is_empty());
    }

    #[test]
    fn an_address_ends_before_its_trailing_punctuation() {
        assert_eq!(parse("See https://example.com/a). #next"), ["next"]);
        assert!(parse("https://example.com/a)#b").is_empty(), "still inside the address");
    }

    #[test]
    fn at_most_ten_distinct_tags() {
        let text = (0..15).map(|n| format!("#t{n}")).collect::<Vec<_>>().join(" ");
        assert_eq!(parse(&text).len(), MAX_PER_POST);
    }

    #[test]
    fn addresses_normalise_the_way_text_does() {
        assert_eq!(normalise("Frieren").as_deref(), Some("frieren"));
        assert_eq!(normalise("#推しの子").as_deref(), Some("推しの子"));
        assert_eq!(normalise("12"), None);
        assert_eq!(normalise("a-b"), None);
        assert_eq!(normalise(""), None);
    }
}
