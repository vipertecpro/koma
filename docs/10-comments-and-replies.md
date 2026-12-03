# Comments and replies: a conversation that loads after the post

A post is where a conversation starts. Under it, fans comment, and anyone can answer a comment in
its thread. Three things make this harder than it sounds: the busiest posts collect hundreds of
comments and shouldn't make the post itself slow, a comment can give away an episode as easily as
a post can, and the numbers the page shows ("214 comments", "Show 6 more replies") must stay right
while people write, delete and get moderated at the same time.

## The table

[`database/migrations/2026_12_05_090000_create_comments.rs`](../database/migrations/2026_12_05_090000_create_comments.rs)

| Column | What it holds |
|---|---|
| `post_id`, `user_id` | The post it's under and who wrote it; deleting either deletes the comment |
| `parent_id` | Empty for a comment that starts a thread; the thread's first comment for a reply |
| `body`, `spoiler` | Up to 1,000 characters, and whether the writer marked it as a spoiler |
| `replies_count` | How many live replies the thread has |
| `removed_at`, `removed_by`, `removal_reason` | Set when staff take it down |

The same migration gives `posts` a `comments_count`. Both counts are stored rather than counted on
every page view: a feed of twenty posts would otherwise run twenty `count(*)`s.

As with posts, the rules live in the database where no code path can skip them:

```sql
CONSTRAINT comments_body_length CHECK (char_length(body) <= 1000 AND char_length(btrim(body)) > 0),
CONSTRAINT comments_not_own_parent CHECK (parent_id IS NULL OR parent_id <> id)
```

### Two levels, not a tree

Replies don't nest. Answering a reply adds to the same thread and starts the text with
`@their_handle`, the way most chat-like apps work. A tree of replies to replies to replies is hard
to read on a phone, hard to page through, and needs a recursive query to draw. With two levels, a
thread is one indexed range scan.

`comments::open_thread` in [`src/actions/comments.rs`](../src/actions/comments.rs) enforces it: replying
to any comment finds the thread's first comment and replies there.

### Indexes for the three ways comments are read

```sql
CREATE INDEX comments_post_index    ON comments (post_id, id DESC)
    WHERE parent_id IS NULL AND removed_at IS NULL;          -- a post's comments, newest first
CREATE INDEX comments_thread_index  ON comments (parent_id, id) WHERE parent_id IS NOT NULL;
CREATE INDEX comments_author_index  ON comments (user_id, id DESC);   -- The Desk, by author
CREATE INDEX comments_removed_index ON comments (id DESC) WHERE removed_at IS NOT NULL;
CREATE INDEX comments_post_id_index ON comments (post_id);   -- for ON DELETE CASCADE from posts
```

The last one is easy to forget. A foreign key with `ON DELETE CASCADE` makes Postgres find every
comment of a post being deleted. The partial `comments_post_index` can't answer that (it leaves out
replies and removed comments), so without a plain index on `post_id` every post deletion would
scan the whole comments table.

## The post first, the comments right after

The post page has three props ([`src/http/handlers/posts.rs`](../src/http/handlers/posts.rs)):

```rust
props! {
    post,
    discussion => inertia::defer(async move || comments::on_post(&on_post, viewer, before).await)
        .append_at("comments")
        .match_on("comments.id"),
    thread => inertia::optional(async move || replies(&in_thread, viewer, thread, after).await),
}
```

- **`inertia::defer`** leaves `discussion` out of the first response. The page draws the post at
  once, then asks for `discussion` on its own. Someone opening a post from a link sees it as fast
  as a post with no comments, however long the conversation underneath.
- **`.append_at("comments")`** marks the list for merging: "Show older comments" asks for the next
  twenty (`router.reload({ only: ['discussion'], data: { before } })`) and the client adds them to
  the list it has, instead of replacing it.
- **`.match_on("comments.id")`** merges by id rather than appending blindly, so a comment that
  arrives twice (someone posted while you scrolled) appears once.
- **`inertia::optional`** never sends `thread` unless the page asks for it by name. "Show 6 more
  replies" asks for exactly that thread's next fifty and nothing else.

Writing a comment uses Inertia's `<Form>` with `only: ['post', 'discussion', 'errors']` and
`reset: ['discussion']`: the server redirects back to the post, and the page reloads just the post
(for its new count) and the first page of comments, starting over so the new comment is on top.
A reply reloads only `post` and `thread`. Either way the reader keeps their scroll position and
whatever else they had open ([`resources/js/components/Comments.tsx`](../resources/js/components/Comments.tsx)).

### Twenty comments with their first replies, in three queries

Each comment shows its first two replies under it. Fetching them one thread at a time would be 20
extra queries per page. Instead one query asks for every thread's first three replies at once:

```sql
SELECT t.id AS parent_id, r.id
FROM unnest(string_to_array($1, ',')::bigint[]) AS t(id)
CROSS JOIN LATERAL (
    SELECT c.id FROM comments c
    WHERE c.parent_id = t.id AND c.removed_at IS NULL
    ORDER BY c.id LIMIT 3
) AS r
LIMIT $2
```

`LATERAL` runs the inner query once per thread id, each a short walk of `comments_thread_index`.
Asking for three and showing two tells the page whether the thread goes on. The ids travel as one
array parameter and the `LIMIT` says how many rows to expect, the plan-cache lesson from
[chapter 09](09-posts.md#a-plan-worth-keeping): one statement text, a cached plan from the sixth
run. Then the comments and their previews are read together through `hydrate`, the same single
door every comment passes through.

## Spoilers in comments

A comment can give the ending away as easily as a post. Two rules cover it:

1. **Under a covered post, nothing.** If the post is covered for you, `on_post` returns no comments
   at all, and the page says they're covered with the post. What people reply to a spoiler is a
   spoiler.
2. **A comment marked as a spoiler follows the post's shield.** When the post is open but the
   shield would still cover it for you (it's about an episode you haven't watched, inside its
   spoiler window), the comment is sent with `body: null` and drawn as a covered strip with a
   "Show spoilers here" link. Once you've watched the episode, it's just a comment.

`hydrate` in [`src/actions/posts.rs`](../src/actions/posts.rs) now tells the comments whether
the post *would* shield spoilers from this reader, as a field that is never serialised:

```rust
#[serde(skip)]
pub shields_spoilers: bool,
```

and a comment is covered when `spoiler && !is_own && post.shields_spoilers`. Your own comments are
never covered. "Show anyway" on the post carries `?show=1`, and every redirect after commenting,
replying or deleting keeps it, so the page doesn't cover things again under your cursor.

## Counting without drifting

The rule: **a post's count is the comments a reader can reach.** A removed comment doesn't count,
and neither does a live reply under a removed first comment, because its thread isn't shown.
Every write changes the counts in the same transaction as the row:

| Action | `posts.comments_count` | thread's `replies_count` |
|---|---|---|
| Comment | +1 | |
| Reply | +1 | +1 |
| Delete a reply | −1 | −1 |
| Delete a thread's first comment | − (1 + its live replies) | (the thread is gone) |
| Staff remove / restore a reply | −1 / +1 (while its thread is live) | −1 / +1 |
| Staff remove / restore a first comment | − / + (1 + its live replies) | |

Two things could still make the counts drift, and both are about timing:

- **Two deletes of the same reply at once**, a double tap, or the reply's author and the post's
  owner together. Both loaded the reply as live, so both would subtract one. The fix is to take
  the answer from the delete itself: the statement reports what it actually removed, and the
  second delete removes nothing.

  ```sql
  WITH gone AS (DELETE FROM comments WHERE id = $1 OR parent_id = $1 RETURNING id, removed_at)
  SELECT count(*) FILTER (WHERE removed_at IS NULL) AS live,
         coalesce(bool_or(id = $1 AND removed_at IS NULL), false) AS was_live
  FROM gone
  ```

- **A reply written while its thread is being deleted.** It isn't in the delete's snapshot, the
  foreign key's cascade removes it anyway, and the post's count stays one too high for good. So
  every change to a post's comments starts by locking the post's row
  (`SELECT id FROM posts WHERE id = $1 FOR UPDATE`). Changes to one post now happen one at a
  time, and a reply checks that its thread is still live under that lock. Comments on different
  posts don't wait for each other.

Each decrement is written `greatest(comments_count - n, 0)`, so even a bug elsewhere can't show
"−1 comments". The counts for fans who were banned after commenting stay as they were: their
comments disappear, but recounting every post they touched on each ban isn't worth it.

The rule also exists as two SQL statements, `comments::RECOUNT`. The seeder sets every count with
them, the tests check that the kept counts match them after each change, and `koma:recount` runs
them to repair counts after someone edits the database by hand, reporting how many were wrong.

### A new reply in a long thread

A thread loads fifty replies at a time. After a reply, the page used to reload the thread from the
start, so in a thread longer than fifty the fan's own reply wasn't on screen. The reply form now
sends the id of the last reply the reader already has (`?after=`), the redirect passes it on, and
the thread reloads from there, with the new reply at the end.

## Who can delete what

| | Who | What happens |
|---|---|---|
| **Delete** | The comment's author, or the author of the post it's under | Gone for good, with its replies if it started a thread |
| **Remove** | Staff with `content.moderate`, ranked above the author | Hidden but kept, with who, when and why; restorable from The Desk |

Letting the post's author delete comments under it is how most social apps handle unwanted replies
on your own post. Anyone else gets a 404, as if the comment didn't exist
(`CommentPolicy::delete` in [`src/models/comment.rs`](../src/models/comment.rs)). Removal follows
the staff rank rule from [chapter 08](08-hardening.md), restoring needs a rank at least the
remover's, and each writes `comment.removed` or `comment.restored` to the audit log in the same
transaction.

What staff removed stays until they've reviewed it. A removed comment can't be deleted by anyone
(it answers 404, since its author can no longer see it), and a thread with a removed reply can't
be deleted either, because deleting the first comment would take the reply with it.

A banned fan's comments disappear for everyone but staff, the same as their posts.

## The Desk

`/desk/comments` lists comments newest first, twenty at a time, with a "Removed" tab and a filter by
author handle
([`resources/js/pages/Desk/Comments/Index.tsx`](../resources/js/pages/Desk/Comments/Index.tsx)).
Each row links to its post and shows the removal reason; staff can remove with a reason or restore
in place.

## Limits

Commenting and replying share one limit: 12 a minute and 500 a day per fan
([`src/routes/throttles.rs`](../src/routes/throttles.rs)). Fast enough for a lively thread, far too
slow for a spam script. Deleting posts and comments has its own, 30 a minute, so a post's owner
can tidy a thread but a script can't empty a busy one. The Desk's removals, restores, suspensions
and bans share a `moderation` limit of 60 a minute and 1,000 a day: plenty for a moderator
clearing a spam wave, not enough for a stolen staff session to take the site down.

## On the phone

The API has the same pieces at `/api/v1`:

| Request | Returns |
|---|---|
| `GET /posts/{post}/comments?before=` | A page of comments with their first replies |
| `POST /posts/{post}/comments` | The new comment |
| `GET /comments/{comment}/replies?after=` | The next replies in a thread |
| `POST /comments/{comment}/replies` | The new reply (to any comment; it joins that thread) |
| `DELETE /comments/{comment}` | `{ "deleted": true }` |

They return the same `CommentCard` JSON the web page gets, so spoilers are covered the same way.

The app's post screen works like the web page: its controller
([`koma-mobile/app/Http/Controllers/PostController.php`](https://github.com/vipertecpro/koma-mobile/blob/main/app/Http/Controllers/PostController.php))
defers `discussion` with `Inertia::defer(...)->append('comments', 'id')`, the PHP twin of the Rust
props above, so the post appears before the API has answered for its comments. Commenting,
replying and deleting go through `CommentController` and `CommentReplyController`, nested under
`/p/{post}` so each can return to the post it came from.

## Seeding

[`src/seeding/comments.rs`](../src/seeding/comments.rs) builds every comment in memory, then sorts
them by time and numbers them, so ids rise with time as they would for real and a reply's thread
already has its id when the reply is written. Like the other seeders, the rows are streamed in with
`COPY` in 8 MB pieces, then inserted with one `INSERT … SELECT`, and the counts are worked out
once at the end with two `UPDATE … FROM (… GROUP BY …)` statements instead of being bumped row by
row.

Activity is skewed the way real conversations are: most posts get a handful of comments soon after
they go up, a few trickle in much later, and about one post in 500 becomes a long conversation of
40 to 200 comments, so the benchmark has something heavy to load. About a third of comments start
a thread, and the post's author writes 30% of the replies. On episode posts, one comment in eight
is a spoiler. One in about 250 is taken down by the moderator.

Posts from the last two minutes get no comments: nobody has answered them yet, and it keeps every
comment after its post. The dev profile makes about 19,000 comments and 22,000 replies in 0.6
seconds.

## Benchmarks

Two scenarios in [`benchmarks/scenarios.txt`](../benchmarks/scenarios.txt) use the post with the
most comments (`{busy_post}`, 439 in the dev seed). `post_busy` loads its page, and `comments`
makes the request the page makes next for its deferred prop. The harness learned a fifth column
for that, `Posts/Show:discussion`: it reads the asset version from the page, then sends the
same `X-Inertia-Partial-Data` headers the browser does, so the JSON for twenty comments and their
reply previews is measured on its own.

| Request | req/s | p50 ms | p95 ms |
|---|--:|--:|--:|
| A post with no comments (`/p/{post}`) | 20,086 | 2.46 | 3.05 |
| The busiest post (`/p/{busy_post}`) | 20,001 | 2.44 | 3.01 |
| Its first twenty comments with replies (only `discussion`) | 9,482 | 5.16 | 6.30 |

The first two rows are the point of deferring: a post with 439 comments opens exactly as fast as
one with none. The comments request reads the post through the shield, then twenty comment ids, the
reply previews and one `hydrate` for all of them, and lands close to the busiest episode's
discussion in [chapter 09](09-posts.md#benchmarks). The previews query uses its cached plan:

```
Planning Time: 0.004 ms
Execution Time: 0.030 ms      -- twenty threads, 52 buffer hits, all in memory
```

The run is in [`benchmarks/results/2026-12-03-post+post_busy+comments/`](../benchmarks/results/2026-12-03-post+post_busy+comments/),
on battery like the others, so compare it with runs from the same machine and hour.

## Tests

| Where | What it proves |
|---|---|
| [`tests/comments.rs`](../tests/comments.rs) | Comments load after the post and a new one is counted; empty or over-long comments and comments under removed posts are refused; replies to a reply join its thread, and the page reads a thread further; spoiler comments follow the post's shield and nothing is sent under a covered post; authors and post owners delete, others get a 404, and counts follow; staff remove and restore below their rank, and a banned fan's comments disappear; the app reads, writes and deletes comments |
| [`koma-mobile/tests/Feature/CommentTest.php`](https://github.com/vipertecpro/koma-mobile/blob/main/tests/Feature/CommentTest.php) | The post screen loads comments after the post, with avatars on the API's host; more of a thread and older comments are asked for by cursor; comments and replies go to the API and come back to the post, uncovered if they were; the API's reason for refusing returns to the composer; deleting |
