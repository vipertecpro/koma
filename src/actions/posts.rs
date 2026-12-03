//! Posts: publishing them with pictures, reading them back through the spoiler shield, and
//! taking them down. Everything that shows a post (profiles, episode pages, the post page, the
//! app and The Desk) reads it through `hydrate`, so the shield's rule can't be skipped by one of
//! them.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use laravel::db;
use laravel::http::UploadedFile;
use laravel::storage;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::blocks::{self, Visibility};
use crate::actions::notifications::About;
use crate::actions::reactions::{self, On, Tally};
use crate::actions::spoilers::{self, Progress};
use crate::actions::{avatars, hashtags, mentions, post_pictures};
// Track B (safety): word, link and spoiler rules.
use crate::actions::rules;
use crate::models::{Episode, Post, Series, User};

pub const MAX_BODY: usize = 2_000;
pub const MAX_PICTURES: usize = 4;
/// Fan art is often tall; 2,048 pixels keeps it sharp on a phone without storing a camera's 48 MP.
const MAX_SIDE: u32 = 2_048;
pub(crate) const PAGE: i64 = 20;

/// A picture ready to store. It has been decoded and encoded again, so camera metadata such as
/// GPS location is gone, and anything that only claimed to be a picture has been refused.
pub struct Picture {
    jpeg: Vec<u8>,
    width: u32,
    height: u32,
    colour: String,
    alt: String,
}

/// Shrinks an upload to fit 2,048 pixels and re-encodes it as a JPEG, noting its average colour
/// for the placeholder shown while it loads. None when it isn't a picture Koma can read.
pub async fn prepare(bytes: Vec<u8>, alt: String) -> laravel::Result<Option<Picture>> {
    let picture = laravel::task::spawn_blocking(move || {
        let image = avatars::decode(&bytes).ok()?;
        let image = match image.width() > MAX_SIDE || image.height() > MAX_SIDE {
            true => image.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3),
            false => image,
        };
        let rgb = image.to_rgb8();
        let [r, g, b] = imageops::thumbnail(&rgb, 1, 1).get_pixel(0, 0).0;

        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&rgb).ok()?;

        Some(Picture {
            jpeg,
            width: rgb.width(),
            height: rgb.height(),
            colour: format!("#{r:02x}{g:02x}{b:02x}"),
            alt: alt.trim().chars().take(300).collect(),
        })
    })
    .await?;

    Ok(picture)
}

/// What a fan wrote, already checked: the series and episode exist and the text fits.
pub struct Draft {
    pub body: String,
    pub series_id: Option<i64>,
    pub episode_number: Option<i32>,
    pub spoiler: bool,
    pub pictures: Vec<Picture>,
    /// Track B (safety): the rule that holds it for a moderator, if one does.
    pub hold: Option<rules::Hold>,
    /// The club it's posted in, if any (track C). Set by `clubs::for_posting`, which checks the
    /// author is a member.
    pub club: Option<InClub>,
    /// The page it's posted as, if any (track C). Set by `pages::for_posting`, which checks the
    /// author manages the page.
    pub page: Option<AsPage>,
}

/// A club a post is written in. A private club's pictures go straight to the private disk.
pub struct InClub {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub private: bool,
}

/// A page a post is written as (track C).
pub struct AsPage {
    pub id: i64,
    pub slug: String,
    pub name: String,
}

/// Stores the pictures, then writes the post and its pictures in one transaction. If storing or
/// the write fails, the files stored so far are deleted again and the first error is returned.
pub async fn publish(author: &User, draft: Draft) -> laravel::Result<i64> {
    // A private club's pictures never touch the public disk (track C), and a held post's start on
    // the private disk, like a removed post's (track B).
    let private = draft.club.as_ref().is_some_and(|club| club.private);
    let disk = storage::disk(match private || draft.hold.is_some() {
        true => "local",
        false => "public",
    })?;
    let mut paths = Vec::with_capacity(draft.pictures.len());
    for picture in &draft.pictures {
        let path = format!("posts/{}.jpg", laravel::str::random(32).to_lowercase());
        if let Err(error) = disk.put(&path, picture.jpeg.clone()).await {
            post_pictures::delete(&paths).await;
            return Err(error);
        }
        paths.push(path);
    }

    let user_id = author.id;
    let body = draft.body.as_str();
    let (series_id, episode_number, spoiler) = (draft.series_id, draft.episode_number, draft.spoiler);
    let images_count = draft.pictures.len() as i16;
    let club_id = draft.club.as_ref().map(|club| club.id);
    let page_id = draft.page.as_ref().map(|page| page.id);
    let held = draft.hold.is_some();

    let written = db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO posts (user_id, body, series_id, episode_number, spoiler, images_count, held, removed_at, \
                 club_id, page_id, created_at, updated_at) \
             VALUES ({user_id}, {body}, {series_id}, {episode_number}, {spoiler}, {images_count}, {held}, \
                 CASE WHEN {held} THEN now() END, {club_id}, {page_id}, now(), now()) \
             RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;

        for (position, (picture, path)) in draft.pictures.iter().zip(&paths).enumerate() {
            let position = position as i16;
            let (width, height) = (picture.width as i32, picture.height as i32);
            let (alt, colour) = (&picture.alt, &picture.colour);
            db::query!(
                "INSERT INTO post_images (post_id, position, path, width, height, alt, colour) \
                 VALUES ({id}, {position}, {path}, {width}, {height}, {alt}, {colour})"
            )
            .statement()
            .await?;
        }
        // Track A: a held post's tags are linked but not counted until a moderator lets it up, and
        // nobody hears about it while only its author can see it. Track C: a club's post stays in
        // the club, so it's never tagged, and no tag page, search or Explore can count or list it.
        if club_id.is_none() {
            hashtags::attach(id, &hashtags::parse(body), !held).await?;
        }
        // Track B (safety): a held post waits on the Proof desk under a report from the rules.
        match &draft.hold {
            Some(hold) => rules::file(hold, "post", id, user_id, body).await?,
            // Track A: fans named in the post hear about it (docs/14).
            None => mentions::notify(author, body, About::PostMention { post_id: id }).await?,
        }

        Ok(id)
    })
    .await;

    if written.is_err() {
        post_pictures::delete(&paths).await;
    }

    written
}

/// The author deleting their own post. The rows go first, then the files, from whichever disk
/// they're on; a file that won't go is logged and left for `koma:prune-pictures`.
pub async fn delete(post: &Post) -> laravel::Result<()> {
    let id = post.id;
    let paths = db::query!("SELECT path FROM post_images WHERE post_id = {id}")
        .select_as::<String>()
        .await?;
    db::transaction(async |_| {
        // A removed post's tags were already taken off their counts. Locked, so a removal
        // landing at the same moment can't take them off twice.
        let live = db::query!("SELECT removed_at IS NULL FROM posts WHERE id = {id} FOR UPDATE")
            .scalar::<bool>()
            .await?;
        if live == Some(true) {
            hashtags::adjust(id, -1).await?;
        }
        db::query!("DELETE FROM posts WHERE id = {id}").delete().await?;

        Ok(())
    })
    .await?;
    post_pictures::delete(&paths).await;

    Ok(())
}

/// Staff taking a post down. It stays in the database, so it can be restored, and its author
/// still sees it with the reason. False when it was already removed. A post held by the rules is
/// already down; removing it gives it the staff member's reason and ends the hold.
pub async fn remove(staff: &User, post: &Post, reason: &str) -> laravel::Result<bool> {
    let (id, staff_id) = (post.id, staff.id);
    // Whether it was live before: a held post's tags were never counted, so only a live one's
    // come off.
    let was_live = db::query!(
        "UPDATE posts SET removed_at = coalesce(removed_at, now()), removed_by = {staff_id}, \
             removal_reason = {reason}, held = false, updated_at = now() \
         WHERE id = {id} AND (removed_at IS NULL OR held) \
         RETURNING old.removed_at IS NULL"
    )
    .scalar::<bool>()
    .await?;
    if was_live == Some(true) {
        hashtags::adjust(id, -1).await?;
    }

    Ok(was_live.is_some())
}

pub async fn restore(post: &Post) -> laravel::Result<bool> {
    let id = post.id;

    db::transaction(async |_| {
        // Locked, so of two moderators letting it up at once, one restores and announces it, and
        // the other finds it up already.
        let held = db::query!("SELECT held FROM posts WHERE id = {id} AND removed_at IS NOT NULL FOR UPDATE")
            .scalar::<bool>()
            .await?;
        let Some(held) = held else {
            return Ok(false);
        };
        db::query!(
            "UPDATE posts SET removed_at = NULL, removed_by = NULL, removal_reason = NULL, held = false, \
                 updated_at = now() \
             WHERE id = {id}"
        )
        .update()
        .await?;
        hashtags::adjust(id, 1).await?;
        // Held by the rules, it was never announced (see `publish`): the fans it names hear now. A
        // post staff took down had been, so putting it back says nothing.
        if held && let Some(author) = User::find(post.user_id).await? {
            mentions::notify(&author, &post.body, About::PostMention { post_id: id }).await?;
        }

        Ok(true)
    })
    .await
}

/// Tidies what a fan wrote before it's checked and kept:
///
/// - removes control characters, the marks that reverse text direction (which can disguise a
///   link), and characters that take no space, so a post can't look empty or hide words;
/// - keeps paragraph breaks but at most one blank line between them, so a post can't be a
///   thousand lines of nothing;
/// - comes out empty when nothing visible is left.
///
/// The zero-width joiner and non-joiner stay: emoji such as 👩‍👩‍👧 and scripts such as Devanagari
/// and Persian need them. They count as nothing visible, though.
pub fn clean(body: &str) -> String {
    let kept: String = body
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| (!c.is_control() || *c == '\n') && !is_hidden(*c))
        .collect();

    let mut cleaned = String::with_capacity(kept.len());
    let mut blank_lines = 0;
    for line in kept.split('\n').map(str::trim_end) {
        blank_lines = match line.is_empty() {
            true => blank_lines + 1,
            false => 0,
        };
        if blank_lines < 2 {
            cleaned.push_str(line);
            cleaned.push('\n');
        }
    }

    match cleaned
        .chars()
        .any(|c| !c.is_whitespace() && !matches!(c, '\u{200C}' | '\u{200D}' | '\u{2800}'))
    {
        true => cleaned.trim().to_owned(),
        false => String::new(),
    }
}

/// Characters that draw nothing and have no use in what fans write here: zero-width spaces, the
/// word joiner and invisible operators, the byte-order mark, soft hyphens, Hangul fillers (a
/// known way to make a blank name), and the direction overrides and isolates.
fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{115F}'
            | '\u{1160}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
    )
}

/// A post as pages and the app show it.
#[derive(Clone, Debug, Serialize)]
pub struct PostCard {
    pub id: i64,
    pub author: Author,
    /// Empty while the post is covered by the spoiler shield: covered text never leaves the
    /// server, so it can't leak into a link preview or the page source.
    pub body: Option<String>,
    pub pictures: Vec<PostPicture>,
    pub pictures_count: i16,
    pub comments_count: i32,
    /// Track A: reactions, most used first, and this reader's own; whether this reader saved it.
    pub reactions: Vec<Tally>,
    pub my_reaction: Option<String>,
    pub saved: bool,
    pub series: Option<PostSeries>,
    /// The club it was posted in. Only ever set for a reader who may see inside the club.
    pub club: Option<PostClub>,
    /// The page it was posted as, shown in place of the person who wrote it.
    pub page: Option<PostPage>,
    pub episode: Option<i32>,
    pub spoiler: bool,
    pub covered: bool,
    pub posted_at: String,
    pub is_own: bool,
    /// Shown only to the author and to staff.
    pub removed: Option<Removal>,
    /// Whether a spoiler about what this post is about would be covered for this reader. Comments
    /// marked as spoilers follow it. Internal: the shield's workings stay on the server.
    #[serde(skip)]
    pub shields_spoilers: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Author {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub verified: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostPicture {
    pub url: String,
    pub width: i32,
    pub height: i32,
    pub alt: String,
    pub colour: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostSeries {
    pub slug: String,
    pub title: String,
    pub theme_colour: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostClub {
    pub slug: String,
    pub name: String,
    pub private: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PostPage {
    pub slug: String,
    pub name: String,
    pub verified: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Removal {
    pub at: String,
    pub reason: Option<String>,
    /// Track B (safety): held by Koma's rules until a moderator decides, rather than removed.
    pub held: bool,
}

/// One page of posts and the cursor for the next, newest first.
#[derive(Clone, Debug, Serialize)]
pub struct Feed {
    pub posts: Vec<PostCard>,
    pub next: Option<i64>,
}

/// Who is looking, which decides what the shield covers and whether removed posts show.
#[derive(Clone, Copy)]
pub enum Reader {
    Fan(Option<i64>),
    Staff,
}

/// What the shield covers on a screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Profiles, episode pages and the post page: what the author marked as a spoiler.
    Marked,
    /// The home feed, which brings posts to you unasked: marked spoilers, and any post about an
    /// episode the shield covers for you, marked or not (docs/12).
    UnseenEpisodes,
    /// The reader chose to see it (`?show=1`).
    Revealed,
}

/// The post a fan wants to react to, save or comment on: one they can see that staff haven't
/// taken down.
pub async fn open(post_id: i64, fan: &User) -> laravel::Result<PostCard> {
    match find(post_id, Reader::Fan(Some(fan.id)), true).await? {
        Some(post) if post.removed.is_none() => Ok(post),
        // `find` already leaves out a post across a block, so a blocked fan gets 404 too.
        _ => Err(laravel::abort(404)),
    }
}

impl Reader {
    /// The signed-in fan reading, if any. Staff read The Desk as nobody in particular.
    pub fn viewer(self) -> Option<i64> {
        match self {
            Reader::Fan(viewer) => viewer,
            Reader::Staff => None,
        }
    }
}

/// One post, if this reader may see it. `reveal` uncovers a spoiler the reader chose to see.
/// Asked for by name, so a mute doesn't hide it; a block does.
pub async fn find(id: i64, reader: Reader, reveal: bool) -> laravel::Result<Option<PostCard>> {
    let cover = match reveal {
        true => Cover::Revealed,
        false => Cover::Marked,
    };
    let visibility = Visibility::of(reader.viewer()).await?;

    Ok(hydrate(&[id], reader, cover, visibility.everywhere())
        .await?
        .into_iter()
        .next())
}

/// A profile's posts. The profile itself answers 404 across a block, so only a block is left out
/// here too: someone who goes to a muted fan's profile sees what they post.
pub async fn by_author(author_id: i64, reader: Reader, before: Option<i64>) -> laravel::Result<Feed> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let ids = db::query!(
        "SELECT id FROM posts WHERE user_id = {author_id} AND removed_at IS NULL AND club_id IS NULL AND page_id IS NULL \
         AND id < {before} ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;
    let visibility = Visibility::of(reader.viewer()).await?;

    feed(ids, reader, Cover::Marked, visibility.everywhere()).await
}

/// An episode's talk: a list the reader didn't ask for by author, so muted fans are left out as
/// well as blocked ones, before the page is cut, so a page is still twenty posts.
pub async fn about_episode(series_id: i64, episode: i32, reader: Reader, before: Option<i64>) -> laravel::Result<Feed> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let visibility = Visibility::of(reader.viewer()).await?;
    let hidden = visibility.in_lists();
    let ids = db::query!(
        "SELECT id FROM posts WHERE series_id = {series_id} AND episode_number = {episode} \
         AND removed_at IS NULL AND club_id IS NULL AND page_id IS NULL AND id < {before} \
         AND user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    feed(ids, reader, Cover::Marked, hidden).await
}

/// A page's posts, newest first (track C). `hydrate` hides them while the page is suspended. The
/// page speaks, not the fan who wrote it, so a block or a mute of a person leaves them in: hiding
/// them would tell the reader who manages the page.
pub async fn on_page(page_id: i64, reader: Reader, before: Option<i64>) -> laravel::Result<Feed> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let ids = db::query!(
        "SELECT id FROM posts WHERE page_id = {page_id} AND removed_at IS NULL AND id < {before} \
         ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    feed(ids, reader, Cover::Marked, "").await
}

/// A club's feed, newest first. The caller has checked the reader may see inside the club, and
/// `hydrate` checks again. Blocked and muted fans are left out before the page is cut, like an
/// episode's talk.
pub async fn in_club(club_id: i64, reader: Reader, before: Option<i64>) -> laravel::Result<Feed> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let visibility = Visibility::of(reader.viewer()).await?;
    let hidden = visibility.in_lists();
    let ids = db::query!(
        "SELECT id FROM posts WHERE club_id = {club_id} AND removed_at IS NULL AND id < {before} \
         AND user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    feed(ids, reader, Cover::Marked, hidden).await
}

/// The Desk's list: live or removed posts, optionally by one author. Banned authors' posts are
/// included, since staff may need to review them.
pub async fn for_desk(removed: bool, author_id: Option<i64>, before: Option<i64>) -> laravel::Result<Feed> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let ids = match (removed, author_id) {
        (false, None) => {
            db::query!("SELECT id FROM posts WHERE removed_at IS NULL AND id < {before} ORDER BY id DESC LIMIT {limit}")
                .select_as::<i64>()
                .await?
        }
        (true, None) => {
            db::query!(
                "SELECT id FROM posts WHERE removed_at IS NOT NULL AND id < {before} ORDER BY id DESC LIMIT {limit}"
            )
            .select_as::<i64>()
            .await?
        }
        (false, Some(author)) => {
            db::query!(
                "SELECT id FROM posts WHERE user_id = {author} AND removed_at IS NULL AND id < {before} \
                 ORDER BY id DESC LIMIT {limit}"
            )
            .select_as::<i64>()
            .await?
        }
        (true, Some(author)) => {
            db::query!(
                "SELECT id FROM posts WHERE user_id = {author} AND removed_at IS NOT NULL AND id < {before} \
                 ORDER BY id DESC LIMIT {limit}"
            )
            .select_as::<i64>()
            .await?
        }
    };

    feed(ids, Reader::Staff, Cover::Marked, "").await
}

/// Turns up to 21 ids, newest first, into a page of 20 and the cursor for the next: the 21st
/// only says whether there is one. Posts by the fans in `hidden` are left out (`hydrate`).
pub(crate) async fn feed(mut ids: Vec<i64>, reader: Reader, cover: Cover, hidden: &str) -> laravel::Result<Feed> {
    let next = (ids.len() as i64 > PAGE).then(|| ids[PAGE as usize - 1]);
    ids.truncate(PAGE as usize);

    Ok(Feed {
        posts: hydrate(&ids, reader, cover, hidden).await?,
        next,
    })
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    user_id: i64,
    body: String,
    episode_number: Option<i32>,
    spoiler: bool,
    images_count: i16,
    comments_count: i32,
    removed_at: Option<Timestamp>,
    removal_reason: Option<String>,
    held: bool,
    created_at: Timestamp,
    author_name: String,
    author_handle: String,
    author_avatar: Option<String>,
    author_verified: bool,
    author_banned: bool,
    series_slug: Option<String>,
    series_title: Option<String>,
    series_colour: Option<String>,
    spoiler_window_days: Option<i32>,
    aired_at: Option<Timestamp>,
    watched: Option<i32>,
    watch_status: Option<String>,
    my_reaction: Option<String>,
    saved: bool,
    club_slug: Option<String>,
    club_name: Option<String>,
    club_private: Option<bool>,
    club_suspended: Option<bool>,
    club_member: bool,
    page_slug: Option<String>,
    page_name: Option<String>,
    page_verified: Option<bool>,
    page_suspended: Option<bool>,
}

#[derive(db::FromRow)]
struct PictureRow {
    post_id: i64,
    position: i16,
    path: String,
    width: i32,
    height: i32,
    alt: String,
    colour: String,
}

/// Loads posts by id, in the order given, with what the shield needs: the episode's air date
/// and the reader's own progress through the series, in the same query. Posts by the fans in
/// `hidden` (see `blocks::Visibility`) are left out for fans; staff see everything. A page's post
/// speaks as the page, so a block or mute of the fan who wrote it doesn't hide it: that would tell
/// the reader who manages the page (track C).
pub(crate) async fn hydrate(ids: &[i64], reader: Reader, cover: Cover, hidden: &str) -> laravel::Result<Vec<PostCard>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let (viewer, staff) = match reader {
        Reader::Fan(viewer) => (viewer, false),
        Reader::Staff => (None, true),
    };
    // One array parameter rather than one per id, and no optional filters: the same statement
    // text for every page, so Postgres can settle on one cached plan instead of planning each
    // request again. Planning this join costs ten times what running it does. The LIMIT never
    // cuts anything (each post appears once); it tells the planner how few rows to expect, so
    // the cached plan still looks right for a single post and doesn't lose to a fresh one.
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let reader_id = viewer.unwrap_or(0);
    let limit = ids.len() as i64;
    let rows = match staff {
        false => {
            db::query!(
                "SELECT p.id, p.user_id, p.body, p.episode_number, p.spoiler, p.images_count, p.comments_count, p.removed_at, \
                    p.removal_reason, p.held, p.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified, \
                    false AS author_banned, \
                    s.slug AS series_slug, s.title AS series_title, s.theme_colour AS series_colour, \
                    s.spoiler_window_days, e.aired_at, w.progress AS watched, w.status AS watch_status, \
                    (SELECT r.kind FROM post_reactions r WHERE r.post_id = p.id AND r.user_id = {reader_id}) AS my_reaction, \
                    EXISTS (SELECT 1 FROM saved_posts sp WHERE sp.user_id = {reader_id} AND sp.post_id = p.id) AS saved, \
                    c.slug AS club_slug, c.name AS club_name, (c.visibility = 'private') AS club_private, \
                    (c.suspended_at IS NOT NULL) AS club_suspended, (cm.user_id IS NOT NULL) AS club_member, \
                    pg.slug AS page_slug, pg.name AS page_name, (pg.verified_at IS NOT NULL) AS page_verified, \
                    (pg.suspended_at IS NOT NULL) AS page_suspended \
             FROM posts p \
             JOIN users u ON u.id = p.user_id \
             LEFT JOIN series s ON s.id = p.series_id \
             LEFT JOIN episodes e ON e.series_id = p.series_id AND e.number = p.episode_number \
             LEFT JOIN watchlist_entries w ON w.series_id = p.series_id AND w.user_id = {reader_id} \
             LEFT JOIN clubs c ON c.id = p.club_id \
             LEFT JOIN club_members cm ON cm.club_id = p.club_id AND cm.user_id = {reader_id} \
             LEFT JOIN pages pg ON pg.id = p.page_id \
             WHERE p.id = ANY(string_to_array({list}, ',')::bigint[]) AND u.banned_at IS NULL \
               AND (p.page_id IS NOT NULL OR p.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
             LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
        // Staff see banned authors' posts too, and never through anyone's watchlist.
        true => {
            db::query!(
                "SELECT p.id, p.user_id, p.body, p.episode_number, p.spoiler, p.images_count, p.comments_count, p.removed_at, \
                    p.removal_reason, p.held, p.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified, \
                    (u.banned_at IS NOT NULL) AS author_banned, \
                    s.slug AS series_slug, s.title AS series_title, s.theme_colour AS series_colour, \
                    s.spoiler_window_days, e.aired_at, NULL::int AS watched, NULL::text AS watch_status, \
                    NULL::text AS my_reaction, false AS saved, \
                    c.slug AS club_slug, c.name AS club_name, (c.visibility = 'private') AS club_private, \
                    (c.suspended_at IS NOT NULL) AS club_suspended, false AS club_member, \
                    pg.slug AS page_slug, pg.name AS page_name, (pg.verified_at IS NOT NULL) AS page_verified, \
                    (pg.suspended_at IS NOT NULL) AS page_suspended \
             FROM posts p \
             JOIN users u ON u.id = p.user_id \
             LEFT JOIN series s ON s.id = p.series_id \
             LEFT JOIN episodes e ON e.series_id = p.series_id AND e.number = p.episode_number \
             LEFT JOIN clubs c ON c.id = p.club_id \
             LEFT JOIN pages pg ON pg.id = p.page_id \
             WHERE p.id = ANY(string_to_array({list}, ',')::bigint[]) \
             LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
    };

    let pictures = db::query!(
        "SELECT post_id, position, path, width, height, alt, colour FROM post_images \
         WHERE post_id = ANY(string_to_array({list}, ',')::bigint[]) ORDER BY post_id, position"
    )
    .select_as::<PictureRow>()
    .await?;
    let mut tallies = reactions::tallies(On::Posts, ids).await?;

    let now = laravel::now().timestamp();
    let mut cards = Vec::with_capacity(rows.len());
    for id in ids {
        let Some(row) = rows.iter().find(|row| row.id == *id) else {
            continue;
        };
        let is_own = viewer == Some(row.user_id);
        // A removed post exists only for its author and for staff.
        if row.removed_at.is_some() && !is_own && !staff {
            continue;
        }
        // A post in a club follows the club (track C): a private club's posts exist only for its
        // members, a suspended club's for nobody but staff. That includes the author: a former
        // member can't keep reading, or writing into, the club through their own post's thread.
        // They can still delete it, since deleting reads the post by its id, not through here.
        let club_private = row.club_private.unwrap_or(false);
        let club_suspended = row.club_suspended.unwrap_or(false);
        if row.club_slug.is_some() && !staff && (club_suspended || (club_private && !row.club_member)) {
            continue;
        }
        // A suspended page's posts are gone for fans, like the page (track C).
        let page_suspended = row.page_suspended.unwrap_or(false);
        if page_suspended && !staff {
            continue;
        }
        let shields_spoilers = cover != Cover::Revealed && !staff && covers_spoilers(row, now);
        let claims = match cover {
            Cover::UnseenEpisodes => row.spoiler || row.episode_number.is_some(),
            Cover::Marked | Cover::Revealed => row.spoiler,
        };
        let covered = claims && !is_own && shields_spoilers;
        // A removed post's pictures, and a banned fan's, are off the public disk. Staff see them
        // through The Desk; the author of a removed post sees how many there were, not the pictures.
        let withheld = row.removed_at.is_some() || row.author_banned;
        // A private or suspended club's pictures are on the private disk too, but its readers may
        // see them, through an address that checks they still may.
        let in_closed_club = club_private || club_suspended || page_suspended;

        cards.push(PostCard {
            id: row.id,
            // A page's post speaks as the page (track C): who manages a page is for its managers
            // and staff, so everyone else gets the page's name and no handle to follow.
            author: match (&row.page_name, staff || is_own) {
                (Some(page_name), false) => Author {
                    name: page_name.clone(),
                    handle: String::new(),
                    avatar_url: None,
                    verified: row.page_verified.unwrap_or(false),
                },
                _ => Author {
                    name: row.author_name.clone(),
                    handle: row.author_handle.clone(),
                    avatar_url: row.author_avatar.as_ref().map(|path| format!("/storage/{path}")),
                    verified: row.author_verified,
                },
            },
            body: (!covered).then(|| row.body.clone()),
            pictures: match covered || (withheld && !staff) {
                true => Vec::new(),
                false => pictures
                    .iter()
                    .filter(|picture| picture.post_id == row.id)
                    .map(|picture| PostPicture {
                        url: match (withheld || (staff && in_closed_club), in_closed_club) {
                            (true, _) => format!("/desk/posts/{}/pictures/{}", row.id, picture.position),
                            (false, true) => format!("/p/{}/pictures/{}", row.id, picture.position),
                            (false, false) => format!("/storage/{}", picture.path),
                        },
                        width: picture.width,
                        height: picture.height,
                        alt: picture.alt.clone(),
                        colour: picture.colour.clone(),
                    })
                    .collect(),
            },
            pictures_count: row.images_count,
            comments_count: row.comments_count,
            reactions: tallies.remove(&row.id).unwrap_or_default(),
            my_reaction: row.my_reaction.clone(),
            saved: row.saved,
            series: row
                .series_slug
                .clone()
                .zip(row.series_title.clone())
                .map(|(slug, title)| PostSeries {
                    slug,
                    title,
                    theme_colour: row.series_colour.clone(),
                }),
            club: row
                .club_slug
                .clone()
                .zip(row.club_name.clone())
                .map(|(slug, name)| PostClub {
                    slug,
                    name,
                    private: club_private,
                }),
            page: row
                .page_slug
                .clone()
                .zip(row.page_name.clone())
                .map(|(slug, name)| PostPage {
                    slug,
                    name,
                    verified: row.page_verified.unwrap_or(false),
                }),
            episode: row.episode_number,
            spoiler: row.spoiler,
            covered,
            posted_at: iso(row.created_at),
            is_own,
            removed: row.removed_at.map(|at| Removal {
                at: iso(at),
                reason: row.removal_reason.clone(),
                held: row.held,
            }),
            shields_spoilers,
        });
    }

    Ok(cards)
}

/// Whether a spoiler about this post's subject is covered for the reader. A spoiler about an
/// episode follows the episode rule; one about a whole series stays covered until the reader has
/// finished it; one about nothing in the catalogue stays covered until the reader asks to see it.
fn covers_spoilers(row: &Row, now: Timestamp) -> bool {
    let progress = row.watched.map(|watched| Progress {
        watched,
        completed: row.watch_status.as_deref() == Some("completed"),
    });

    match (row.series_slug.is_some(), row.episode_number) {
        (true, Some(episode)) => spoilers::is_covered(
            progress,
            episode,
            row.aired_at,
            row.spoiler_window_days.unwrap_or(30),
            now,
        ),
        (true, None) => !progress.is_some_and(|progress| progress.completed),
        (false, _) => true,
    }
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// A post as the composer sends it, on the website and from the app.
#[laravel::input]
#[validate(authenticated)]
pub struct PostForm {
    /// Generous on purpose: a browser sends a form's line breaks as two characters, and `draft`
    /// checks the 2,000 after cleaning, which is the length the fan sees.
    #[validate(max_length(4000))]
    pub body: Option<String>,
    #[serde(default)]
    #[validate(max_items(4), image, max_kilobytes(10240))]
    pub photos: Vec<UploadedFile>,
    /// A description of each picture, in the same order, for people using screen readers.
    #[serde(default)]
    #[validate(max_items(4), each(max_length(300)))]
    pub alts: Vec<String>,
    #[validate(max_length(120))]
    pub series: Option<String>,
    #[validate(min_value(1), max_value(10000))]
    pub episode: Option<i32>,
    #[serde(default)]
    pub spoiler: bool,
    /// The slug of the club to post in (track C). Checked by `clubs::for_posting`.
    #[validate(max_length(60))]
    pub club: Option<String>,
    /// The slug of the page to post as (track C). Checked by `pages::for_posting`.
    #[validate(max_length(60))]
    pub page: Option<String>,
}

/// Checks the form against the catalogue and turns its pictures into ones safe to keep.
pub async fn draft(author: &User, form: PostForm) -> laravel::Result<Draft> {
    let body = clean(form.body.as_deref().unwrap_or_default());
    if body.chars().count() > MAX_BODY {
        invalid!(body => "Keep it to 2,000 characters.");
    }
    if body.is_empty() && form.photos.is_empty() {
        invalid!(body => "Write something or add a picture.");
    }
    blocks::refuse_mentions(author.id, &body).await?;
    // Track B (safety): word, link and spoiler rules read the text and the pictures' descriptions.
    let hold = rules::check(&format!("{body}\n{}", form.alts.join("\n")), form.spoiler).await?;

    let slug = form.series.as_deref().map(str::trim).filter(|slug| !slug.is_empty());
    let series = match slug {
        Some(slug) => match Series::query().filter(Series::slug.eq(slug)).first().await? {
            Some(series) => Some(series),
            None => invalid!(series => "That series isn't in the catalogue."),
        },
        None => None,
    };
    let episode_number = match (&series, form.episode) {
        (Some(series), Some(number)) => match episode_exists(series.id, number).await? {
            true => Some(number),
            false => invalid!(episode => format!("{} has no episode {number} yet.", series.title)),
        },
        (None, Some(_)) => invalid!(episode => "Choose the series first."),
        (_, None) => None,
    };

    let mut pictures = Vec::with_capacity(form.photos.len());
    for (index, photo) in form.photos.iter().enumerate() {
        let alt = form.alts.get(index).cloned().unwrap_or_default();
        match prepare(photo.bytes().await?.to_vec(), alt).await? {
            Some(picture) => pictures.push(picture),
            None => invalid!(photos => format!(
                "Picture {} couldn't be read. Use a JPEG, PNG or WebP up to 8,192 pixels on a side.",
                index + 1
            )),
        }
    }

    Ok(Draft {
        body,
        series_id: series.as_ref().map(|series| series.id),
        episode_number,
        spoiler: form.spoiler,
        pictures,
        hold,
        club: None,
        page: None,
    })
}

pub async fn episode_exists(series_id: i64, number: i32) -> laravel::Result<bool> {
    Ok(Episode::query()
        .filter(Episode::series_id.eq(series_id))
        .filter(Episode::number.eq(number))
        .first()
        .await?
        .is_some())
}
