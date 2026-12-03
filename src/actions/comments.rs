//! Comments and replies: writing them, reading them back through the post's spoiler shield, and
//! taking them down. Every list reads through `hydrate`, as posts do, so banned authors and covered
//! spoilers are handled in one place.
//!
//! A conversation is two levels deep: comments on the post, newest first, and each comment's
//! replies, oldest first, so a thread reads top to bottom. Replying to a reply joins the same thread.

use laravel::db;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::posts::{self, Author, PostCard, Reader, Removal};
use crate::models::{Comment, User};

pub const MAX_BODY: usize = 1_000;
const PAGE: i64 = 20;
/// Replies shown under each comment before "Show more replies".
const PREVIEW: i64 = 2;
const THREAD_PAGE: i64 = 50;

/// A comment or reply as the website and the app send it.
#[laravel::input]
#[validate(authenticated)]
pub struct CommentForm {
    #[validate(required, max_length(1000))]
    pub body: String,
    #[serde(default)]
    pub spoiler: bool,
}

/// A comment as pages and the app show it.
#[derive(Clone, Debug, Serialize)]
pub struct CommentCard {
    pub id: i64,
    pub post_id: i64,
    pub parent_id: Option<i64>,
    pub author: Author,
    /// Empty while covered: like a post's, a covered comment's text never leaves the server.
    pub body: Option<String>,
    pub spoiler: bool,
    pub covered: bool,
    pub posted_at: String,
    pub is_own: bool,
    /// The comment's author may delete it, and so may the author of the post it's on.
    pub can_delete: bool,
    /// Shown only to staff, in The Desk.
    pub removed: Option<Removal>,
    pub replies_count: i32,
    /// The first replies under a comment; a reply's own list is always empty.
    pub replies: Vec<CommentCard>,
    /// Where the rest of the thread starts, when there is more of it to read.
    pub replies_next: Option<i64>,
}

/// One page of a post's comments, newest first, and the cursor for older ones.
#[derive(Clone, Debug, Serialize)]
pub struct Comments {
    pub comments: Vec<CommentCard>,
    pub next: Option<i64>,
}

/// One page of a thread's replies, oldest first, and the cursor for the rest.
#[derive(Clone, Debug, Serialize)]
pub struct Replies {
    pub thread: i64,
    pub replies: Vec<CommentCard>,
    pub next: Option<i64>,
}

/// The post a fan wants to comment on, if they can see it and it hasn't been taken down.
pub async fn open_post(post_id: i64, fan: &User) -> laravel::Result<PostCard> {
    match posts::find(post_id, Reader::Fan(Some(fan.id)), true).await? {
        Some(post) if post.removed.is_none() => Ok(post),
        _ => Err(laravel::abort(404)),
    }
}

/// The thread a reply joins: the comment itself, or the first comment of the thread it's in.
/// Not found when either is gone, removed or hidden from this fan.
pub async fn open_thread(comment: &Comment, fan: &User) -> laravel::Result<Comment> {
    let root_id = comment.parent_id.unwrap_or(comment.id);
    let reader = Reader::Fan(Some(fan.id));
    let (Some(root), Some(_), Some(_)) = (
        Comment::find(root_id).await?,
        find(root_id, reader).await?,
        find(comment.id, reader).await?,
    ) else {
        return Err(laravel::abort(404));
    };
    open_post(root.post_id, fan).await?;

    Ok(root)
}

/// Writes a comment, or a reply when `thread` is given, and counts it on the post and thread.
pub async fn write(author: &User, post_id: i64, thread: Option<&Comment>, form: CommentForm) -> laravel::Result<i64> {
    let body = posts::clean(&form.body);
    if body.is_empty() {
        invalid!(body => "Write something first.");
    }
    if body.chars().count() > MAX_BODY {
        invalid!(body => "Keep it to 1,000 characters.");
    }

    let (user_id, spoiler) = (author.id, form.spoiler);
    let parent_id = thread.map(|thread| thread.id);

    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO comments (post_id, user_id, parent_id, body, spoiler, created_at, updated_at) \
             VALUES ({post_id}, {user_id}, {parent_id}, {body}, {spoiler}, now(), now()) RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;

        count(post_id, parent_id, 1).await?;

        Ok(id)
    })
    .await
}

/// Deletes a comment and, for a thread's first comment, its replies, then takes them off the counts.
pub async fn delete(comment: &Comment) -> laravel::Result<()> {
    let (id, post_id, parent_id, live) = (
        comment.id,
        comment.post_id,
        comment.parent_id,
        comment.removed_at.is_none(),
    );

    db::transaction(async |_| {
        let gone = db::query!(
            "WITH gone AS (DELETE FROM comments WHERE id = {id} OR parent_id = {id} RETURNING removed_at) \
             SELECT count(*) FILTER (WHERE removed_at IS NULL) FROM gone"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

        db::query!("UPDATE posts SET comments_count = greatest(comments_count - {gone}, 0) WHERE id = {post_id}")
            .update()
            .await?;
        if let (Some(thread), true) = (parent_id, live) {
            db::query!("UPDATE comments SET replies_count = greatest(replies_count - 1, 0) WHERE id = {thread}")
                .update()
                .await?;
        }

        Ok(())
    })
    .await
}

/// Staff taking a comment down. It stays, so it can be restored. False when it already was.
pub async fn remove(staff: &User, comment: &Comment, reason: &str) -> laravel::Result<bool> {
    let (id, staff_id) = (comment.id, staff.id);
    let (post_id, parent_id) = (comment.post_id, comment.parent_id);

    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE comments SET removed_at = now(), removed_by = {staff_id}, removal_reason = {reason}, \
             updated_at = now() WHERE id = {id} AND removed_at IS NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            count(post_id, parent_id, -1).await?;
        }

        Ok(changed == 1)
    })
    .await
}

pub async fn restore(comment: &Comment) -> laravel::Result<bool> {
    let id = comment.id;
    let (post_id, parent_id) = (comment.post_id, comment.parent_id);

    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE comments SET removed_at = NULL, removed_by = NULL, removal_reason = NULL, updated_at = now() \
             WHERE id = {id} AND removed_at IS NOT NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            count(post_id, parent_id, 1).await?;
        }

        Ok(changed == 1)
    })
    .await
}

async fn count(post_id: i64, thread: Option<i64>, by: i32) -> laravel::Result<()> {
    db::query!("UPDATE posts SET comments_count = greatest(comments_count + {by}, 0) WHERE id = {post_id}")
        .update()
        .await?;
    if let Some(thread) = thread {
        db::query!("UPDATE comments SET replies_count = greatest(replies_count + {by}, 0) WHERE id = {thread}")
            .update()
            .await?;
    }

    Ok(())
}

/// One comment, if this reader may see it: its author isn't banned and staff haven't removed it.
pub async fn find(id: i64, reader: Reader) -> laravel::Result<Option<CommentCard>> {
    let (viewer, staff) = reader_parts(reader);
    Ok(hydrate(&[id], viewer, staff, None).await?.into_iter().next())
}

/// A page of the post's comments, newest first, each with its first replies. Nothing while the
/// post itself is covered: what people say under a spoiler gives it away too.
pub async fn on_post(post: &PostCard, viewer: Option<i64>, before: Option<i64>) -> laravel::Result<Comments> {
    if post.covered {
        return Ok(Comments {
            comments: Vec::new(),
            next: None,
        });
    }

    let (post_id, before, limit) = (post.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let mut ids = db::query!(
        "SELECT id FROM comments WHERE post_id = {post_id} AND parent_id IS NULL AND removed_at IS NULL \
         AND id < {before} ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;
    let next = (ids.len() as i64 > PAGE).then(|| ids[PAGE as usize - 1]);
    ids.truncate(PAGE as usize);

    let comments = with_replies(&ids, post, viewer).await?;

    Ok(Comments { comments, next })
}

/// A page of a thread's replies, oldest first, after the reply `after`.
pub async fn in_thread(
    thread: &Comment,
    post: &PostCard,
    viewer: Option<i64>,
    after: Option<i64>,
) -> laravel::Result<Replies> {
    if post.covered {
        return Ok(Replies {
            thread: thread.id,
            replies: Vec::new(),
            next: None,
        });
    }

    let (thread_id, after, limit) = (thread.id, after.unwrap_or(0), THREAD_PAGE + 1);
    let mut ids = db::query!(
        "SELECT id FROM comments WHERE parent_id = {thread_id} AND removed_at IS NULL AND id > {after} \
         ORDER BY id LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;
    let next = (ids.len() as i64 > THREAD_PAGE).then(|| ids[THREAD_PAGE as usize - 1]);
    ids.truncate(THREAD_PAGE as usize);

    Ok(Replies {
        thread: thread.id,
        replies: hydrate(&ids, viewer, false, Some(post)).await?,
        next,
    })
}

/// The Desk's list: live or removed comments and replies, newest first, optionally by one author.
pub async fn for_desk(removed: bool, author_id: Option<i64>, before: Option<i64>) -> laravel::Result<Comments> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let author = author_id.unwrap_or(0);
    let mut ids =
        match (removed, author_id.is_some()) {
            (false, false) => {
                db::query!(
                    "SELECT id FROM comments WHERE removed_at IS NULL AND id < {before} ORDER BY id DESC LIMIT {limit}"
                )
                .select_as::<i64>()
                .await?
            }
            (true, false) => db::query!(
                "SELECT id FROM comments WHERE removed_at IS NOT NULL AND id < {before} ORDER BY id DESC LIMIT {limit}"
            )
            .select_as::<i64>()
            .await?,
            (false, true) => {
                db::query!(
                    "SELECT id FROM comments WHERE user_id = {author} AND removed_at IS NULL AND id < {before} \
                 ORDER BY id DESC LIMIT {limit}"
                )
                .select_as::<i64>()
                .await?
            }
            (true, true) => {
                db::query!(
                    "SELECT id FROM comments WHERE user_id = {author} AND removed_at IS NOT NULL AND id < {before} \
                 ORDER BY id DESC LIMIT {limit}"
                )
                .select_as::<i64>()
                .await?
            }
        };
    let next = (ids.len() as i64 > PAGE).then(|| ids[PAGE as usize - 1]);
    ids.truncate(PAGE as usize);

    Ok(Comments {
        comments: hydrate(&ids, None, true, None).await?,
        next,
    })
}

/// The comments, each with its first replies, in the order given.
async fn with_replies(ids: &[i64], post: &PostCard, viewer: Option<i64>) -> laravel::Result<Vec<CommentCard>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    #[derive(db::FromRow)]
    struct Preview {
        parent_id: i64,
        id: i64,
    }
    // One query for every thread's first replies, one more than shown so we know if there are others.
    let list = join(ids);
    let (per_thread, limit) = (PREVIEW + 1, ids.len() as i64 * (PREVIEW + 1));
    let previews = db::query!(
        "SELECT t.id AS parent_id, r.id FROM unnest(string_to_array({list}, ',')::bigint[]) AS t(id) \
         CROSS JOIN LATERAL (SELECT c.id FROM comments c WHERE c.parent_id = t.id AND c.removed_at IS NULL \
                             ORDER BY c.id LIMIT {per_thread}) AS r \
         LIMIT {limit}"
    )
    .select_as::<Preview>()
    .await?;

    let mut all = ids.to_vec();
    all.extend(previews.iter().map(|preview| preview.id));
    let mut cards = hydrate(&all, viewer, false, Some(post)).await?;
    let replies = cards.split_off(cards.iter().take_while(|card| card.parent_id.is_none()).count());

    for card in &mut cards {
        let fetched: Vec<i64> = previews
            .iter()
            .filter(|preview| preview.parent_id == card.id)
            .map(|preview| preview.id)
            .collect();
        let shown = &fetched[..fetched.len().min(PREVIEW as usize)];
        card.replies = replies
            .iter()
            .filter(|reply| shown.contains(&reply.id))
            .cloned()
            .collect();
        card.replies_next = (fetched.len() as i64 > PREVIEW).then(|| shown.last().copied().unwrap_or(0));
    }

    Ok(cards)
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    post_id: i64,
    user_id: i64,
    parent_id: Option<i64>,
    body: String,
    spoiler: bool,
    replies_count: i32,
    removed_at: Option<Timestamp>,
    removal_reason: Option<String>,
    created_at: Timestamp,
    author_name: String,
    author_handle: String,
    author_avatar: Option<String>,
    author_verified: bool,
}

/// Loads comments by id, in the order given. With `post`, spoilers follow that post's shield for
/// this reader; without one (The Desk) nothing is covered.
async fn hydrate(
    ids: &[i64],
    viewer: Option<i64>,
    staff: bool,
    post: Option<&PostCard>,
) -> laravel::Result<Vec<CommentCard>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    // The same shape as posts::hydrate: one array parameter and a LIMIT, so one cached plan fits
    // every page size.
    let (list, limit) = (join(ids), ids.len() as i64);
    let rows = match staff {
        false => {
            db::query!(
                "SELECT c.id, c.post_id, c.user_id, c.parent_id, c.body, c.spoiler, c.replies_count, c.removed_at, \
                    c.removal_reason, c.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified \
                 FROM comments c JOIN users u ON u.id = c.user_id \
                 WHERE c.id = ANY(string_to_array({list}, ',')::bigint[]) AND u.banned_at IS NULL \
                 LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
        true => {
            db::query!(
                "SELECT c.id, c.post_id, c.user_id, c.parent_id, c.body, c.spoiler, c.replies_count, c.removed_at, \
                    c.removal_reason, c.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified \
                 FROM comments c JOIN users u ON u.id = c.user_id \
                 WHERE c.id = ANY(string_to_array({list}, ',')::bigint[]) \
                 LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
    };

    let mut cards = Vec::with_capacity(rows.len());
    for id in ids {
        let Some(row) = rows.iter().find(|row| row.id == *id) else {
            continue;
        };
        // Fans never see a removed comment, even their own: The Desk is where removals live.
        if row.removed_at.is_some() && !staff {
            continue;
        }
        let is_own = viewer == Some(row.user_id);
        let covered = row.spoiler && !is_own && post.is_some_and(|post| post.shields_spoilers);

        cards.push(CommentCard {
            id: row.id,
            post_id: row.post_id,
            parent_id: row.parent_id,
            author: Author {
                name: row.author_name.clone(),
                handle: row.author_handle.clone(),
                avatar_url: row.author_avatar.as_ref().map(|path| format!("/storage/{path}")),
                verified: row.author_verified,
            },
            body: (!covered).then(|| row.body.clone()),
            spoiler: row.spoiler,
            covered,
            posted_at: iso(row.created_at),
            is_own,
            can_delete: is_own || post.is_some_and(|post| post.is_own),
            removed: match staff {
                true => row.removed_at.map(|at| Removal {
                    at: iso(at),
                    reason: row.removal_reason.clone(),
                }),
                false => None,
            },
            replies_count: row.replies_count,
            replies: Vec::new(),
            replies_next: None,
        });
    }

    Ok(cards)
}

fn reader_parts(reader: Reader) -> (Option<i64>, bool) {
    match reader {
        Reader::Fan(viewer) => (viewer, false),
        Reader::Staff => (None, true),
    }
}

fn join(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}
