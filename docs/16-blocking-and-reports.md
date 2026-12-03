# Blocking, muting and reports: one rule for who sees what

A fan network needs a way to step away from someone without asking anyone's permission. Koma
gives fans two, and they mean different things:

| | Block | Mute |
|---|---|---|
| Who it affects | Both fans | Only the fan who mutes |
| Their profile | Neither can open the other's | Still opens if you go looking |
| Their posts and comments | Gone from every page, list and API answer, both ways | Gone from lists you didn't ask for: episode talk, comment threads, and later feeds, search and notifications |
| Following | Ended both ways, and neither can follow again | Unchanged |
| Replying and mentioning | Neither can comment on the other's posts, reply in their threads or `@mention` them | Unchanged |
| Are they told? | No | No |

Both are managed from the "more" menu on a profile and from **Settings → Safety**.

This chapter is also the guide for every other part of Koma that shows people's things (feeds,
messages, clubs, search, notifications): there is one rule, it lives in one file, and it costs
one array parameter per query.

## The tables

[`database/migrations/2026_12_11_090000_create_blocks_and_mutes.rs`](../database/migrations/2026_12_11_090000_create_blocks_and_mutes.rs)

```sql
CREATE TABLE blocks (
    blocker_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    blocked_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CONSTRAINT blocks_not_self CHECK (blocker_id <> blocked_id));
CREATE INDEX blocks_blocked_index ON blocks (blocked_id, blocker_id);
```

`mutes` has the same shape. One row per pair, so blocking twice is a no-op (`ON CONFLICT DO
NOTHING`), and the primary key answers "whom did I block?" in one range scan. A block works both
ways, so every signed-in page also asks "who blocked me?", and that needs the second index the
other way round. The check constraint keeps a fan from blocking themself even if a code path
forgets to.

## One rule, in one file

[`src/actions/blocks.rs`](../src/actions/blocks.rs) is the only place that decides who is hidden
from whom. A handler asks once per request:

```rust
let visibility = Visibility::of(viewer).await?;   // one query: both sides of blocks, plus mutes
```

and gets two lists back, as strings of comma-separated ids:

- `visibility.everywhere()`: fans a block stands between, either way. Use it for things the reader
  asked for **by name**: a profile, a post's own page, a comment's own link.
- `visibility.in_lists()`: the same, plus everyone the reader muted. Use it for lists the reader
  **didn't** ask for: an episode's talk, a post's comments, a home feed, search results, a club's
  posts.

Every query that shows people's things adds the same line:

```sql
AND p.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])
```

Three things make this the right shape:

1. **One statement text.** The ids travel as a single bound parameter, so the SQL is identical for
   a fan who has blocked nobody and one who has blocked fifty people. Postgres prepares it once
   and reuses the plan. Building `NOT IN (1, 2, 3)` by hand would make a new statement for every
   different count, the plan-cache lesson from
   [chapter 09](09-posts.md#a-plan-worth-keeping).
2. **Nothing to special-case.** For a guest, or a fan with no blocks or mutes, the string is
   empty, `string_to_array('', ',')` is an empty array, and `x <> ALL('{}')` is true. No `if`
   around the query, no second version of it.
3. **It filters inside the index scan.** The lists are short (a few ids for nearly everyone), so
   Postgres checks each candidate row against them as it reads, and the `LIMIT` still stops the
   scan early. No join to `blocks` per row.

`Visibility` also answers single questions in Rust, for pages about one person:
`visibility.hides(user_id)` (a block either way) and `visibility.hides_in_lists(user_id)`.

### Where it's applied today

| Path | Filter | File |
|---|---|---|
| Profile page, its followers and following, watchlist and fan card | 404 when a block stands between | `src/http/handlers/profiles.rs`, `followers.rs`, `following.rs`, `watchlists.rs`, `fan_cards.rs` |
| A profile's posts | `everywhere` | `posts::by_author` |
| A post's own page | `everywhere` | `posts::find` |
| An episode's talk | `in_lists` | `posts::about_episode` |
| A post's comments and a thread's replies, with their previews | `in_lists` | `comments::on_post`, `comments::in_thread` |
| A comment's own link | `everywhere` | `comments::find` |
| The same reads in the API | the same functions | `src/http/handlers/api/*` |

The Desk is the exception on purpose: staff read with an empty list (`posts::for_desk`), because
a moderator must see what they're judging.

### Using it from another part of Koma

A home feed, a club's posts or a message list does what `posts::about_episode` does:

```rust
use crate::actions::blocks::Visibility;

let visibility = Visibility::of(Some(me.id)).await?;
let hidden = visibility.in_lists();            // a list the reader didn't ask for by name
let ids = db::query!(
    "SELECT id FROM posts WHERE club_id = {club} AND removed_at IS NULL \
       AND user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
     ORDER BY id DESC LIMIT 20"
).select_as::<Id>().await?;
```

A write that reaches another fan (a message, an invitation, a notification) asks
`blocks::between(a, b)` first and refuses quietly. A notification about a muted fan is simply
not sent.

## Writes that reach the other fan

Hiding things isn't enough: the blocked fan mustn't be able to reach the blocker either.

- **Follow.** `follows::follow` checks `blocks::between` inside its transaction and does nothing
  when a block stands between them.
- **Comments and replies.** Commenting on a post, or replying in a thread, finds the post or
  comment with the `everywhere` filter first, so a blocked fan gets the same 404 as for a post
  that doesn't exist.
- **Mentions.** `blocks::refuse_mentions` reads the `@handles` in a post or comment
  (`blocks::mentioned_handles`, the same characters a handle allows, not counting email
  addresses) and refuses the text with "You can't mention @handle." The message names the handle
  the writer typed, which they already know, and nothing more.
- **Block back, mute.** A fan who has been blocked can't open the blocker's profile, so they can't
  block or mute them either: those routes answer 404 too.

### Blocking while a follow is on its way

Blocking deletes any follow between the two. Without care, a follow that started a moment before
the block could land after it:

1. Ben's follow request checks for a block: none.
2. Ayu's block goes in and deletes follows: none yet.
3. Ben's follow is inserted. Ben now follows someone who blocked him.

Both `blocks::block` and `follows::follow` start by locking the two fans' rows, always in id order
so two requests can't deadlock each other (`follows::lock_pair`):

```sql
SELECT id FROM users WHERE id IN ($1, $2) ORDER BY id FOR NO KEY UPDATE
```

Whichever comes second waits for the first to commit. If the follow came first, the block finds
it and deletes it (and the follower counts go down with it); if the block came first, the follow
finds the block and stops. `FOR NO KEY UPDATE` is the weakest lock that serialises the two: it
doesn't block other reads, or inserts into tables that reference `users`.

## What each fan sees

**The blocked fan** sees a 404 on every page of the blocker's: profile, followers, following,
watchlist, fan card, posts. That's the same answer as for an account that doesn't exist, so the
block isn't announced, and the blocker's things simply aren't there.

**The blocker** still sees the profile they came to, reduced to who it is, what the block means,
and an Unblock button. No posts, no follow button.

**Muting** leaves the profile alone. Opening a muted fan's profile shows their posts with a quiet
line above them: "You muted @handle. Their posts stay out of your feeds and threads."

**Settings → Safety** lists both, newest first, with Unblock and Unmute next to each name. The
list stops at 200 and says so; nobody has needed more, and an unbounded list would be one page
someone could make slow.

## The API

The app and any other client use the same rules through the same functions:

| Request | Answer |
|---|---|
| `GET /api/v1/me/blocks`, `GET /api/v1/me/mutes` | `{ "data": [{ id, name, handle, avatar_url, since }] }` |
| `POST /api/v1/users/{handle}/block` | `{ "blocking": true }` |
| `DELETE /api/v1/users/{handle}/block` | `{ "blocking": false }` |
| `POST`/`DELETE /api/v1/users/{handle}/mute` | `{ "muting": true }` / `{ "muting": false }` |
| `GET /api/v1/users/{handle}` | adds `blocking` and `muting`; 404 to a blocked fan |

Every write goes through the fan's own token, so the only blocks anyone can change are their own.
The handle in the path names the *other* fan; there's no route that takes a block's id, so there's
no id to guess.

## The Desk

A person's page in The Desk shows how many fans have blocked and muted them: a useful signal when
weighing a report, without telling staff who. Staff never see anyone's block list.

## Limits

Blocking, unblocking, muting and unmuting share one bucket: 30 a minute and 500 a day
(`throttles::blocks` in [`src/routes/throttles.rs`](../src/routes/throttles.rs)). Tidying who you
see is a few taps; a script toggling thousands of rows to churn other fans' follow counts is not.

## On the phone

The app ([koma-mobile](https://github.com/vipertecpro/koma-mobile)) calls the same API with the
fan's own token:

- A profile has a "more" button next to Follow that opens a sheet with Mute and Block, each with a
  line saying what it does. Someone you blocked shows the same reduced card as on the web, and the
  app doesn't ask the API for their posts at all.
- **Me → Blocked and muted** opens the Safety screen: both lists, with Unblock and Unmute.
- A 404 from the API (someone who blocked you) shows the app's Not found screen, the same as for an
  account that doesn't exist.

`tests/Feature/SafetyTest.php` in the app checks each of these against a faked API, including that
every toggle goes out with the fan's own token.

## Seeding

[`src/seeding/safety.rs`](../src/seeding/safety.rs) gives one fan in fifty a block or three and one
in twenty-five a mute or three, then deletes any follow between a blocked pair and counts those
fans' followers again, so the seeded data obeys the same rule as the app. The demo account has
blocked fans 11 and 12 and muted 13 and 14, and fan 15 has blocked the demo account, so every
state can be seen on a fresh machine.

## Benchmarks

Three scenarios sign in as the demo account first (`as=demo@koma.test` in
[`benchmarks/scenarios.txt`](../benchmarks/scenarios.txt); the harness signs in once and reuses the
session cookie):

- `episode_talk_signed` and `comments_signed`: the busiest episode and post with the demo
  account's blocks and mutes applied. They should cost about what the guest versions do.
- `safety_settings`: Settings → Safety.

First run, 3 December 2026, with other builds running beside it (load average 21, so read the
numbers as a ceiling, not a baseline):

| Scenario | req/s | p95 ms | Budget |
|---|--:|--:|---|
| `episode_talk` (guest) | 7,048 | 11.3 | p95 ≤ 60, ≥ 1,000 req/s |
| `episode_talk_signed` | 5,249 | 13.2 | the same |
| `comments` (guest) | 11,579 | 5.4 | the same |
| `comments_signed` | 5,058 | 17.5 | the same |
| `safety_settings` | 6,729 | 7.8 | the same |

A signed-in request does more than a guest's whether or not anyone is blocked: it opens the
encrypted session cookie, loads the fan, reads their visibility lists and writes the cookie back. The full results are in
[`benchmarks/results/2026-12-03-profile+episode_talk+episode_talk_signed+comments+comments_signed+safety_settings/`](../benchmarks/results/);
see [Benchmarks](../benchmarks/README.md) for how to read them.

## Tests

[`tests/blocks.rs`](../tests/blocks.rs) checks the rule through every path, web and API:

- Blocking ends follows both ways and keeps both fans' counts true, and a later follow does
  nothing.
- A blocked fan gets 404 on the blocker's profile, followers, following, watchlist, fan card and
  posts, on the web and through the API, and can't follow, block back or mute.
- The blocker sees the reduced profile with the way back, and no posts.
- Blocked fans' posts and comments vanish from episode talk, post pages, comment threads and
  their API twins, both ways; commenting, replying and mentioning are refused.
- Muting quiets lists for the muter only: other fans still see everything.
- Settings → Safety lists and undoes both, and nobody can undo someone else's block.
- Mentions are read the way handles are written (`@Ayu.Chan,` is `ayu.chan`; an email address is
  not a mention).
