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

use crate::actions::blocks::{self, Visibility};
use crate::actions::mentions;
use crate::actions::notifications::{self, About};
use crate::actions::posts::{self, Author, PostCard, Reader, Removal};
use crate::actions::reactions::{self, On, Tally};
// Track B (safety): word, link and spoiler rules.
use crate::actions::rules;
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
    /// As with posts, `write` checks the 1,000 after cleaning.
    #[validate(required, max_length(2000))]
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
    /// Track A: reactions, most used first, and this reader's own.
    pub reactions: Vec<Tally>,
    pub my_reaction: Option<String>,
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

/// A comment just written, and whether Koma's rules held it for a moderator (track B).
pub struct Written {
    pub id: i64,
    pub held: bool,
}

/// Writes a comment, or a reply when `thread` is given, and counts it on the post and thread. A
/// comment the rules hold is written already down and isn't counted until a moderator lets it up.
pub async fn write(
    author: &User,
    post_id: i64,
    thread: Option<&Comment>,
    form: CommentForm,
) -> laravel::Result<Written> {
    let body = posts::clean(&form.body);
    if body.is_empty() {
        invalid!(body => "Write something first.");
    }
    if body.chars().count() > MAX_BODY {
        invalid!(body => "Keep it to 1,000 characters.");
    }
    blocks::refuse_mentions(author.id, &body).await?;
    // Track B (safety): under a spoiler post, a comment is behind the post's shield already.
    let under_spoiler = db::query!("SELECT spoiler FROM posts WHERE id = {post_id}")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    let hold = rules::check(&body, form.spoiler || under_spoiler).await?;
    let held = hold.is_some();

    let (user_id, spoiler) = (author.id, form.spoiler);
    let parent_id = thread.map(|thread| thread.id);

    db::transaction(async |_| {
        lock_post(post_id).await?;
        // The thread may have been deleted or removed since the fan opened it. Checked under the
        // lock, so a reply can't slip into a thread while it's being deleted and go uncounted.
        if let Some(thread) = parent_id
            && !is_live(thread).await?
        {
            return Err(laravel::abort(404));
        }

        let id = db::query!(
            "INSERT INTO comments (post_id, user_id, parent_id, body, spoiler, held, removed_at, created_at, updated_at) \
             VALUES ({post_id}, {user_id}, {parent_id}, {body}, {spoiler}, {held}, CASE WHEN {held} THEN now() END, \
                 now(), now()) RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;

        match &hold {
            Some(hold) => rules::file(hold, "comment", id, user_id, &body).await?,
            None => {
                add(post_id, 1).await?;
                if let Some(thread) = parent_id {
                    add_replies(thread, 1).await?;
                }
            }
        }

        // Track A: who hears about it (docs/14). Not while the rules hold it: nobody else can see it.
        // A moderator letting it up announces it then (`restore`).
        if !held {
            announce(author, post_id, parent_id, id, &body).await?;
        }

        Ok(Written { id, held })
    })
    .await
}

/// Tells who should hear about a comment once others can read it: the post's author, or the
/// thread's starter for a reply, and the fans it mentions.
async fn announce(author: &User, post_id: i64, thread: Option<i64>, id: i64, body: &str) -> laravel::Result<()> {
    let (recipient, about) = match thread {
        Some(thread_id) => (
            db::query!("SELECT user_id FROM comments WHERE id = {thread_id}")
                .scalar::<i64>()
                .await?,
            About::Reply { post_id, thread_id },
        ),
        None => (
            db::query!("SELECT user_id FROM posts WHERE id = {post_id}")
                .scalar::<i64>()
                .await?,
            About::Comment { post_id },
        ),
    };
    if let Some(recipient) = recipient {
        notifications::notify(recipient, author, about).await?;
    }

    mentions::notify(
        author,
        body,
        About::CommentMention {
            post_id,
            comment_id: id,
        },
    )
    .await
}

/// Deletes a comment and, for a thread's first comment, its replies, then takes off the counts
/// what the delete actually took, not what the comment looked like when the request began.
pub async fn delete(comment: &Comment) -> laravel::Result<()> {
    let (id, post_id, parent_id) = (comment.id, comment.post_id, comment.parent_id);

    #[derive(db::FromRow)]
    struct Gone {
        live: i64,
        was_live: bool,
    }

    db::transaction(async |_| {
        lock_post(post_id).await?;
        let thread_live = match parent_id {
            Some(thread) => is_live(thread).await?,
            None => true,
        };
        let gone = db::query!(
            "WITH gone AS (DELETE FROM comments WHERE id = {id} OR parent_id = {id} RETURNING id, removed_at) \
             SELECT count(*) FILTER (WHERE removed_at IS NULL) AS live, \
                    coalesce(bool_or(id = {id} AND removed_at IS NULL), false) AS was_live \
             FROM gone"
        )
        .select_as::<Gone>()
        .await?
        .into_iter()
        .next()
        .unwrap_or(Gone {
            live: 0,
            was_live: false,
        });

        // A first comment takes its live replies with it, but only if it was readable itself: a
        // removed thread's replies were already off the post's count.
        let readable = match (gone.was_live, parent_id) {
            (false, _) => 0,
            (true, None) => gone.live,
            (true, Some(_)) => i64::from(thread_live),
        };
        add(post_id, -readable).await?;
        if let (Some(thread), true) = (parent_id, gone.was_live) {
            add_replies(thread, -1).await?;
        }

        Ok(())
    })
    .await
}

/// Staff taking a comment down. It stays, so it can be restored. False when it already was. A
/// comment held by the rules is already down and was never counted; removing it gives it the
/// staff member's reason and ends the hold, and leaves the counts alone.
pub async fn remove(staff: &User, comment: &Comment, reason: &str) -> laravel::Result<bool> {
    let (id, staff_id) = (comment.id, staff.id);
    let (post_id, parent_id) = (comment.post_id, comment.parent_id);

    #[derive(db::FromRow)]
    struct Removed {
        replies_count: i32,
        was_held: bool,
    }

    db::transaction(async |_| {
        lock_post(post_id).await?;
        let removed = db::query!(
            "UPDATE comments c SET removed_at = coalesce(c.removed_at, now()), removed_by = {staff_id}, \
                 removal_reason = {reason}, held = false, updated_at = now() \
             FROM (SELECT id, held FROM comments WHERE id = {id}) old \
             WHERE c.id = old.id AND (c.removed_at IS NULL OR c.held) \
             RETURNING c.replies_count, old.held AS was_held"
        )
        .select_one_as::<Removed>()
        .await?;
        let Some(removed) = removed else {
            return Ok(false);
        };
        if !removed.was_held {
            recount_after(post_id, parent_id, removed.replies_count, -1).await?;
        }

        Ok(true)
    })
    .await
}

pub async fn restore(comment: &Comment) -> laravel::Result<bool> {
    let id = comment.id;
    let (post_id, parent_id) = (comment.post_id, comment.parent_id);

    db::transaction(async |_| {
        lock_post(post_id).await?;
        // Read under the post's lock, so of two moderators letting it up at once, one restores it
        // and announces it, and the other finds it up already.
        let held = db::query!("SELECT held FROM comments WHERE id = {id} AND removed_at IS NOT NULL")
            .scalar::<bool>()
            .await?;
        let Some(held) = held else {
            return Ok(false);
        };
        let replies = db::query!(
            "UPDATE comments SET removed_at = NULL, removed_by = NULL, removal_reason = NULL, held = false, \
                 updated_at = now() \
             WHERE id = {id} RETURNING replies_count"
        )
        .scalar::<i32>()
        .await?
        .unwrap_or(0);
        recount_after(post_id, parent_id, replies, 1).await?;
        // Held by the rules, it was never announced (see `write`). A comment staff took down had
        // been, so putting it back says nothing.
        if held && let Some(author) = User::find(comment.user_id).await? {
            announce(&author, post_id, parent_id, id, &comment.body).await?;
        }

        Ok(true)
    })
    .await
}

/// What the counts mean, in SQL: a thread's live replies, and the comments on a post a reader can
/// reach. A reply under a removed first comment can't be read, so it isn't counted. The seeder
/// sets the counts with these, and `koma:recount` repairs them; both report the rows changed.
pub const RECOUNT: [&str; 2] = [
    "UPDATE comments t SET replies_count = c.n FROM ( \
         SELECT t.id, count(r.id)::int AS n FROM comments t \
         LEFT JOIN comments r ON r.parent_id = t.id AND r.removed_at IS NULL \
         WHERE t.parent_id IS NULL GROUP BY t.id) c \
     WHERE t.id = c.id AND t.replies_count <> c.n",
    "UPDATE posts p SET comments_count = c.n FROM ( \
         SELECT p.id, (count(c.id) FILTER (WHERE c.parent_id IS NULL OR t.removed_at IS NULL))::int AS n \
         FROM posts p \
         LEFT JOIN comments c ON c.post_id = p.id AND c.removed_at IS NULL \
         LEFT JOIN comments t ON t.id = c.parent_id \
         GROUP BY p.id) c \
     WHERE p.id = c.id AND p.comments_count <> c.n",
];

/// The counts after a comment is removed (`by` = -1) or restored (+1). A first comment takes its
/// live replies on and off the post's count with it; a reply counts on the post only while its
/// thread is live.
async fn recount_after(post_id: i64, parent_id: Option<i64>, replies: i32, by: i64) -> laravel::Result<()> {
    match parent_id {
        None => add(post_id, by * (1 + i64::from(replies))).await,
        Some(thread) => {
            add_replies(thread, by).await?;
            match is_live(thread).await? {
                true => add(post_id, by).await,
                false => Ok(()),
            }
        }
    }
}

/// Every change to a post's comments starts here: the post's row stays locked until the change
/// commits, so changes to one post's counts happen one at a time.
async fn lock_post(post_id: i64) -> laravel::Result<()> {
    db::query!("SELECT id FROM posts WHERE id = {post_id} FOR UPDATE")
        .scalar::<i64>()
        .await?;

    Ok(())
}

async fn is_live(comment_id: i64) -> laravel::Result<bool> {
    Ok(
        db::query!("SELECT removed_at IS NULL FROM comments WHERE id = {comment_id}")
            .scalar::<bool>()
            .await?
            .unwrap_or(false),
    )
}

async fn add(post_id: i64, by: i64) -> laravel::Result<()> {
    if by != 0 {
        db::query!("UPDATE posts SET comments_count = greatest(comments_count + {by}, 0) WHERE id = {post_id}")
            .update()
            .await?;
    }

    Ok(())
}

async fn add_replies(thread: i64, by: i64) -> laravel::Result<()> {
    db::query!("UPDATE comments SET replies_count = greatest(replies_count + {by}, 0) WHERE id = {thread}")
        .update()
        .await?;

    Ok(())
}

/// One comment, if this reader may see it: its author isn't banned, no block stands between them
/// and staff haven't removed it.
pub async fn find(id: i64, reader: Reader) -> laravel::Result<Option<CommentCard>> {
    let (viewer, staff) = reader_parts(reader);
    let visibility = Visibility::of(viewer).await?;
    Ok(hydrate(&[id], viewer, staff, None, visibility.everywhere())
        .await?
        .into_iter()
        .next())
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

    // A thread is a list the reader didn't ask for by author: muted fans leave it as well as blocked.
    let visibility = Visibility::of(viewer).await?;
    let hidden = visibility.in_lists();
    let (post_id, before, limit) = (post.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let mut ids = db::query!(
        "SELECT id FROM comments WHERE post_id = {post_id} AND parent_id IS NULL AND removed_at IS NULL \
         AND id < {before} AND user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
         ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;
    let next = (ids.len() as i64 > PAGE).then(|| ids[PAGE as usize - 1]);
    ids.truncate(PAGE as usize);

    let comments = with_replies(&ids, post, viewer, hidden).await?;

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

    let visibility = Visibility::of(viewer).await?;
    let hidden = visibility.in_lists();
    let (thread_id, after, limit) = (thread.id, after.unwrap_or(0), THREAD_PAGE + 1);
    let mut ids = db::query!(
        "SELECT id FROM comments WHERE parent_id = {thread_id} AND removed_at IS NULL AND id > {after} \
         AND user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) ORDER BY id LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;
    let next = (ids.len() as i64 > THREAD_PAGE).then(|| ids[THREAD_PAGE as usize - 1]);
    ids.truncate(THREAD_PAGE as usize);

    Ok(Replies {
        thread: thread.id,
        replies: hydrate(&ids, viewer, false, Some(post), hidden).await?,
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
        comments: hydrate(&ids, None, true, None, "").await?,
        next,
    })
}

/// The comments, each with its first replies, in the order given. Replies by fans in `hidden`
/// are skipped, so a thread's preview still shows two replies when there are two to show.
async fn with_replies(
    ids: &[i64],
    post: &PostCard,
    viewer: Option<i64>,
    hidden: &str,
) -> laravel::Result<Vec<CommentCard>> {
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
                             AND c.user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
                             ORDER BY c.id LIMIT {per_thread}) AS r \
         LIMIT {limit}"
    )
    .select_as::<Preview>()
    .await?;

    let mut all = ids.to_vec();
    all.extend(previews.iter().map(|preview| preview.id));
    let mut cards = hydrate(&all, viewer, false, Some(post), hidden).await?;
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
    held: bool,
    created_at: Timestamp,
    author_name: String,
    author_handle: String,
    author_avatar: Option<String>,
    author_verified: bool,
    my_reaction: Option<String>,
}

/// Loads comments by id, in the order given. With `post`, spoilers follow that post's shield for
/// this reader; without one (The Desk) nothing is covered. Fans never get comments by the fans
/// in `hidden` (see `blocks::Visibility`).
async fn hydrate(
    ids: &[i64],
    viewer: Option<i64>,
    staff: bool,
    post: Option<&PostCard>,
    hidden: &str,
) -> laravel::Result<Vec<CommentCard>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    // The same shape as posts::hydrate: one array parameter and a LIMIT, so one cached plan fits
    // every page size.
    let (list, limit, viewer_id) = (join(ids), ids.len() as i64, viewer.unwrap_or(0));
    let rows = match staff {
        false => {
            db::query!(
                "SELECT c.id, c.post_id, c.user_id, c.parent_id, c.body, c.spoiler, c.replies_count, c.removed_at, \
                    c.removal_reason, c.held, c.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified, \
                    (SELECT r.kind FROM comment_reactions r WHERE r.comment_id = c.id AND r.user_id = {viewer_id}) AS my_reaction \
                 FROM comments c JOIN users u ON u.id = c.user_id \
                 WHERE c.id = ANY(string_to_array({list}, ',')::bigint[]) AND u.banned_at IS NULL \
                   AND c.user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
                 LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
        true => {
            db::query!(
                "SELECT c.id, c.post_id, c.user_id, c.parent_id, c.body, c.spoiler, c.replies_count, c.removed_at, \
                    c.removal_reason, c.held, c.created_at, u.name AS author_name, u.handle AS author_handle, \
                    u.avatar_path AS author_avatar, (u.verified_at IS NOT NULL) AS author_verified, \
                    NULL::text AS my_reaction \
                 FROM comments c JOIN users u ON u.id = c.user_id \
                 WHERE c.id = ANY(string_to_array({list}, ',')::bigint[]) \
                 LIMIT {limit}"
            )
            .select_as::<Row>()
            .await?
        }
    };

    let mut tallies = reactions::tallies(On::Comments, ids).await?;

    let mut cards = Vec::with_capacity(rows.len());
    for id in ids {
        let Some(row) = rows.iter().find(|row| row.id == *id) else {
            continue;
        };
        let is_own = viewer == Some(row.user_id);
        // Fans never see a removed comment, even their own: The Desk is where removals live. The
        // one exception is a comment the rules hold, which its author may open by itself (track B):
        // the app shows it as held right after writing it. Lists never include it.
        let held_own = row.held && is_own;
        if row.removed_at.is_some() && !staff && !held_own {
            continue;
        }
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
            removed: match staff || held_own {
                true => row.removed_at.map(|at| Removal {
                    at: iso(at),
                    reason: row.removal_reason.clone(),
                    held: row.held,
                }),
                false => None,
            },
            replies_count: row.replies_count,
            reactions: tallies.remove(&row.id).unwrap_or_default(),
            my_reaction: row.my_reaction.clone(),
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
