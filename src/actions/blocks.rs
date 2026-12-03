//! Blocking and muting, and the one rule for who sees whose things.
//!
//! - **A block works both ways.** Neither fan sees the other's profile, posts or comments, and
//!   neither can follow, reply to or mention the other. Blocking ends any follow between them.
//! - **A mute is one way and silent.** The muted fan's posts and comments leave the lists the
//!   muter reads (feeds, threads, and later search and notifications). Their profile still opens
//!   if the muter goes looking, and they are never told.
//!
//! Every query that shows people's things asks [`Visibility::of`] once per request and leaves the
//! ids it returns out, with one array parameter so the statement text never changes:
//!
//! ```sql
//! AND p.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])
//! ```
//!
//! where `hidden` is [`Visibility::everywhere`] for something the reader asked for by name (a
//! profile, a post's own page) and [`Visibility::in_lists`] for a list they didn't (an episode's
//! talk, a post's comments, a home feed, search results, a club's posts). Writes that reach
//! another fan ask [`between`] first. See docs/16-blocking-and-reports.md.

use std::collections::HashSet;

use laravel::db;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::follows;
use crate::models::User;

/// Whose things one reader never sees, worked out once per request.
#[derive(Clone, Debug, Default)]
pub struct Visibility {
    blocked: HashSet<i64>,
    muted: HashSet<i64>,
    everywhere: String,
    in_lists: String,
}

impl Visibility {
    /// For a guest, or anyone who has neither blocked, been blocked nor muted: nothing is hidden.
    pub fn none() -> Self {
        Self::default()
    }

    /// One indexed read from each side of `blocks`, and the reader's mutes.
    pub async fn of(viewer: Option<i64>) -> laravel::Result<Self> {
        let Some(viewer) = viewer else {
            return Ok(Self::none());
        };

        #[derive(db::FromRow)]
        struct Row {
            id: i64,
            muted: bool,
        }
        let rows = db::query!(
            "SELECT blocked_id AS id, false AS muted FROM blocks WHERE blocker_id = {viewer} \
             UNION ALL SELECT blocker_id, false FROM blocks WHERE blocked_id = {viewer} \
             UNION ALL SELECT muted_id, true FROM mutes WHERE muter_id = {viewer}"
        )
        .select_as::<Row>()
        .await?;

        let mut visibility = Self::none();
        for row in rows {
            match row.muted {
                true => visibility.muted.insert(row.id),
                false => visibility.blocked.insert(row.id),
            };
        }
        visibility.everywhere = join(visibility.blocked.iter());
        visibility.in_lists = join(visibility.blocked.union(&visibility.muted));

        Ok(visibility)
    }

    /// The fans hidden from this reader wherever they look: blocked either way. Bind it as the
    /// array parameter in the filter above.
    pub fn everywhere(&self) -> &str {
        &self.everywhere
    }

    /// The fans hidden from lists the reader didn't ask for by name: blocked either way, or muted.
    pub fn in_lists(&self) -> &str {
        &self.in_lists
    }

    /// Whether a block stands between the reader and `user_id`, either way.
    pub fn hides(&self, user_id: i64) -> bool {
        self.blocked.contains(&user_id)
    }

    /// Whether the reader muted `user_id`, or a block hides them anyway.
    pub fn hides_in_lists(&self, user_id: i64) -> bool {
        self.blocked.contains(&user_id) || self.muted.contains(&user_id)
    }
}

/// How the reader stands with one other fan, for their profile page.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Relation {
    /// The reader blocked them.
    pub blocking: bool,
    /// They blocked the reader. Never sent to the page: a blocked fan sees a 404 instead.
    #[serde(skip)]
    pub blocked_by: bool,
    pub muting: bool,
}

pub async fn relation(viewer: i64, other: i64) -> laravel::Result<Relation> {
    #[derive(db::FromRow)]
    struct Row {
        blocking: bool,
        blocked_by: bool,
        muting: bool,
    }
    let row = db::query!(
        "SELECT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = {viewer} AND blocked_id = {other}) AS blocking, \
                EXISTS (SELECT 1 FROM blocks WHERE blocker_id = {other} AND blocked_id = {viewer}) AS blocked_by, \
                EXISTS (SELECT 1 FROM mutes WHERE muter_id = {viewer} AND muted_id = {other}) AS muting"
    )
    .select_one_as::<Row>()
    .await?;

    Ok(row
        .map(|row| Relation {
            blocking: row.blocking,
            blocked_by: row.blocked_by,
            muting: row.muting,
        })
        .unwrap_or_default())
}

/// Whether either fan has blocked the other. Every write that reaches another fan asks this.
pub async fn between(a: i64, b: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM blocks WHERE (blocker_id = {a} AND blocked_id = {b}) \
                                             OR (blocker_id = {b} AND blocked_id = {a}))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Answers 404 when a block stands between the reader and `user`, as if the page didn't exist.
pub async fn refuse_if_hidden(viewer: Option<&User>, user: &User) -> laravel::Result<()> {
    match viewer {
        Some(viewer) if viewer.id != user.id && between(viewer.id, user.id).await? => Err(laravel::abort(404)),
        _ => Ok(()),
    }
}

/// Blocks `them` and ends any follow between the two, in one transaction. Both fans' rows are
/// locked first, in id order, the same lock `follows::follow` takes, so a follow racing the block
/// either lands first and is removed, or waits and finds the block. False when already blocked.
pub async fn block(me: &User, them: &User) -> laravel::Result<bool> {
    if me.id == them.id {
        return Ok(false);
    }
    let (blocker, blocked) = (me.id, them.id);

    db::transaction(async |_| {
        follows::lock_pair(blocker, blocked).await?;
        let inserted = db::query!(
            "INSERT INTO blocks (blocker_id, blocked_id) VALUES ({blocker}, {blocked}) ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;
        follows::sever(blocker, blocked).await?;

        Ok(inserted.rows_affected() == 1)
    })
    .await
}

pub async fn unblock(me: &User, them: &User) -> laravel::Result<bool> {
    let (blocker, blocked) = (me.id, them.id);
    let deleted = db::query!("DELETE FROM blocks WHERE blocker_id = {blocker} AND blocked_id = {blocked}")
        .delete()
        .await?;

    Ok(deleted == 1)
}

pub async fn mute(me: &User, them: &User) -> laravel::Result<bool> {
    if me.id == them.id {
        return Ok(false);
    }
    let (muter, muted) = (me.id, them.id);
    let inserted =
        db::query!("INSERT INTO mutes (muter_id, muted_id) VALUES ({muter}, {muted}) ON CONFLICT DO NOTHING")
            .insert()
            .await?;

    Ok(inserted.rows_affected() == 1)
}

pub async fn unmute(me: &User, them: &User) -> laravel::Result<bool> {
    let (muter, muted) = (me.id, them.id);
    let deleted = db::query!("DELETE FROM mutes WHERE muter_id = {muter} AND muted_id = {muted}")
        .delete()
        .await?;

    Ok(deleted == 1)
}

/// Someone on a settings list: who, and since when.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct Listed {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub since: String,
}

/// How many people a settings list shows. Past this the page says how many more there are.
pub const LIST_LIMIT: i64 = 200;

/// The people `me` has blocked, newest first.
pub async fn blocked_by_me(me: i64) -> laravel::Result<Vec<Listed>> {
    let limit = LIST_LIMIT;
    db::query!(
        "SELECT u.id, u.name, u.handle, '/storage/' || u.avatar_path AS avatar_url, to_char(b.created_at, 'FMDD Mon YYYY') AS since \
         FROM blocks b JOIN users u ON u.id = b.blocked_id \
         WHERE b.blocker_id = {me} ORDER BY b.created_at DESC, u.id DESC LIMIT {limit}"
    )
    .select_as::<Listed>()
    .await
}

/// The people `me` has muted, newest first.
pub async fn muted_by_me(me: i64) -> laravel::Result<Vec<Listed>> {
    let limit = LIST_LIMIT;
    db::query!(
        "SELECT u.id, u.name, u.handle, '/storage/' || u.avatar_path AS avatar_url, to_char(m.created_at, 'FMDD Mon YYYY') AS since \
         FROM mutes m JOIN users u ON u.id = m.muted_id \
         WHERE m.muter_id = {me} ORDER BY m.created_at DESC, u.id DESC LIMIT {limit}"
    )
    .select_as::<Listed>()
    .await
}

/// How many fans have blocked and muted someone: a signal for The Desk, never who.
pub async fn counts_against(user_id: i64) -> laravel::Result<(i64, i64)> {
    #[derive(db::FromRow)]
    struct Row {
        blocked: i64,
        muted: i64,
    }
    let row = db::query!(
        "SELECT (SELECT count(*) FROM blocks WHERE blocked_id = {user_id}) AS blocked, \
                (SELECT count(*) FROM mutes WHERE muted_id = {user_id}) AS muted"
    )
    .select_one_as::<Row>()
    .await?;

    Ok(row.map(|row| (row.blocked, row.muted)).unwrap_or((0, 0)))
}

/// Refuses text that mentions (`@handle`) someone a block stands between the writer and. The
/// message names the handle the writer typed, which they already know.
pub async fn refuse_mentions(author: i64, text: &str) -> laravel::Result<()> {
    let handles = mentioned_handles(text);
    if handles.is_empty() {
        return Ok(());
    }
    let list = handles.join(",");
    let refused = db::query!(
        "SELECT u.handle FROM users u \
         WHERE u.handle = ANY(string_to_array({list}, ',')) AND u.id <> {author} \
           AND EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = {author} AND b.blocked_id = u.id) \
                                               OR (b.blocker_id = u.id AND b.blocked_id = {author})) \
         LIMIT 1"
    )
    .scalar::<String>()
    .await?;

    match refused {
        Some(handle) => invalid!(body => format!("You can't mention @{handle}.")),
        None => Ok(()),
    }
}

/// The handles a text mentions, lower-cased and without repeats: `@` then 3 to 30 of the
/// characters a handle allows, not preceded by a word character (so emails don't count).
pub fn mentioned_handles(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut handles: Vec<String> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let follows_word = index > 0 && (chars[index - 1].is_alphanumeric() || chars[index - 1] == '_');
        if chars[index] == '@' && !follows_word {
            let handle: String = chars[index + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == '_' || **c == '.')
                .collect::<String>()
                .trim_end_matches('.')
                .to_ascii_lowercase();
            index += handle.chars().count();
            if (3..=30).contains(&handle.len()) && !handles.contains(&handle) {
                handles.push(handle);
            }
        }
        index += 1;
    }
    handles.truncate(20);

    handles
}

fn join<'a>(ids: impl Iterator<Item = &'a i64>) -> String {
    let mut ids: Vec<i64> = ids.copied().collect();
    ids.sort_unstable();
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}
