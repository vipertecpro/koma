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

Both are managed from the "more" menu on a profile and from **Settings → Safety**. When stepping
away isn't enough, a fan **reports** the post, comment or profile to staff; the second half of
this chapter covers that.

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

The app ([koma-mobile](https://github.com/vipertecpro/koma-mobile)) uses the API above with the
fan's own token, and the same rules hold there because the same functions answer. A 404 from the
API (someone who blocked you) is the app's Not found screen, the same as for an account that
doesn't exist. The app is being rebuilt as native screens; the first web-view version of the
block and mute screens is tested in its `tests/Feature/SafetyTest.php` against a faked API.

## Seeding

[`src/seeding/safety.rs`](../src/seeding/safety.rs) gives one fan in fifty a block or three and one
in twenty-five a mute or three, then deletes any follow between a blocked pair and counts those
fans' followers again, so the seeded data obeys the same rule as the app. The demo account has
blocked fans 11 and 12 and muted 13 and 14, and fan 15 has blocked the demo account, so every
state can be seen on a fresh machine.

Reports come last, chosen from ids so the same seed gives the same queue: about one post in 150,
one comment in 400 and one fan in 230 is reported by one to four fans, never by themself, across a
block or about something already removed. The demo account has filed three, so Settings → Safety
shows the list, and signing in as `moderator@koma.test` shows a full Proof desk.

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

After reports were added, Settings → Safety also lists the demo account's reports (one more
indexed query): 10,670 req/s, p95 7.4 ms, on battery with a load average of 54, so again a
ceiling. The `proof_desk` scenario is in place but skipped for now: the benchmark server runs as
production, where The Desk sends staff without two-step sign-in to set it up, and the harness
learns to sign staff in with a code in [chapter 17](17-the-proof-desk.md). Results:
[`benchmarks/results/2026-12-03-safety_settings+proof_desk/`](../benchmarks/results/).

## Reports

A report is a fan telling staff that something breaks the guidelines. Fans can report three kinds
of thing today:

| Where | How |
|---|---|
| Someone else's post | The flag in the post's corner |
| Someone else's comment or reply | **Report** under it |
| Someone else's profile | **Report @handle** in the profile's "more" menu |

Each opens the same sheet, [`ReportSheet`](../packages/ui/src/components/Report.tsx): twelve
reasons as chips, a line explaining whichever is picked, an optional note of up to 500
characters (required for "Something else"), and **Send report**. The reasons:

| Key | What the fan reads |
|---|---|
| `spoiler` | Unmarked spoiler |
| `spam` | Spam or scam |
| `harassment` | Harassment or bullying |
| `hate` | Hate speech |
| `sexual` | Sexual content |
| `child_safety` | Sexualises a minor (characters who are children count) |
| `violence` | Violence or threats |
| `self_harm` | Self-harm or suicide (the sheet says to call 112 first if someone is in danger) |
| `impersonation` | Pretending to be someone |
| `privacy` | Shares private information |
| `copyright` | Pirated episodes or stolen art |
| `other` | Something else |

The keys live in three places, the server's `reports::REASONS`, the sheet's `REPORT_REASONS` and
the table's check constraint, and `the_reasons_match_everywhere` in
[`tests/reports.rs`](../tests/reports.rs) fails if they drift apart.

### A type and an id, not a foreign key

[`database/migrations/2026_12_11_100000_create_reports.rs`](../database/migrations/2026_12_11_100000_create_reports.rs)

```sql
CREATE TABLE reports (
    id bigserial PRIMARY KEY,
    reporter_id bigint REFERENCES users (id) ON DELETE SET NULL,
    target_type text NOT NULL,            -- 'post', 'comment', 'user' or 'message'
    target_id bigint NOT NULL,
    target_user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reason text NOT NULL,
    note text,                            -- at most 500 characters
    excerpt text,                         -- what the reporter saw, at most 1,000
    status text NOT NULL DEFAULT 'open',  -- 'open' or 'closed'
    created_at timestamptz NOT NULL DEFAULT now(),
    closed_at timestamptz, ...);
CREATE UNIQUE INDEX reports_one_open_index ON reports (reporter_id, target_type, target_id)
    WHERE status = 'open';
```

A foreign key would need one column per kind of thing. Messages, market listings and clubs will
be reportable too, so a report names a **type and an id**, and a new kind of thing needs three
changes: widen `reports_target_type_check`, add an arm to `reports::target` that looks the thing
up the way the reporter would read it, and offer the sheet on its page.

Messages were the first to follow that recipe, at the merge with track D. A message's report keeps
**no excerpt**: messages are private to their members, so their text never lands in a plain-text
table. Staff read a reported message on The Desk's conversation page, one at a time and audited
(chapter 23), and only while a report about it is open. A member can report a message they could
read (`conversation_desk::reportable`); an outsider gets `404`, its author the usual "your own
things" answer. On the Proof desk a message is decided like a profile: warn, suspend or ban,
never "removed".

Two columns are copies on purpose:

- `target_user_id` is whose thing it is. The Desk can show everything reported about one fan, and
  the reports go when that fan's account does.
- `excerpt` is the text as the reporter saw it. An author who edits or deletes a post after it's
  reported doesn't change what staff judge. Staff see it in the Proof desk and nowhere else.

### Only what you can see

`reports::target` looks the thing up through `posts::find` or `comments::find` as the reporter, so
the report form follows the same rule as every page: a post behind a block (either way), one staff
removed, or a banned fan's, is a **404**, exactly like an id that never existed. The form can't be
used to learn whether something hidden is there. Profiles differ in one way: a fan can report
someone **they** blocked (blocking and reporting go together), but someone who blocked them is a
404, as their profile is.

Your own things are refused with a message instead ("You can't report your own things. You can
delete them instead."), since you already know they exist.

### One open report per fan per thing

The partial unique index settles it in the database: the insert is `ON CONFLICT ... WHERE status =
'open' DO NOTHING`, so a double tap, or two tabs at once, writes one row, and the second answer is
"You've already reported this." Once staff close a report, the same fan can report the thing
again if it comes back.

### What the reporter hears

- At once: "Thanks for telling us. We'll look at it and let you know what we decide." Nothing
  tells the person reported, and nothing anywhere names who reported.
- Later: **Settings → Safety → Your reports** lists each report, newest first, thirty at a time
  with a keyset cursor: what it was about, whose, the reason, the date, and whether it's still
  waiting. The Proof desk ([chapter 17](17-the-proof-desk.md)) adds the outcome, never who decided.

### The Proof desk's queue

`/desk/proofs` groups open reports by what they're about, so twenty reports of one post are one
item with a count. The order is the order staff should work in: urgent reasons first
(`child_safety`, `self_harm`, `violence`), then the most reported, then the longest waiting. Each
item shows the excerpt, the reasons (most reported first), the author and a link to see it in
place. A post or comment its author deleted after it was reported stays in the queue with the
excerpt, marked as deleted, because deleting doesn't undo what was posted. Only staff whose role
includes moderating content see the queue; for anyone else it's a 404 (fans) or a 403 (staff
without that permission).

Grouping and that order can't be paged with a keyset cursor, so the queue is capped at 100 items
and says how many wait in all; deciding items brings the next ones up.

### The API

| Request | Answer |
|---|---|
| `GET /api/v1/reports/reasons` | `{ "data": [{ key, label }], "note_limit": 500 }` in the sheet's order |
| `POST /api/v1/reports` with `{ target_type, target_id, reason, note? }` | `201 { "reported": true, "already": false, "message" }`, or `200` with `"already": true` |
| `GET /api/v1/me/reports?before=` | `{ "data": [{ id, target_type, reason, about, status, filed }], "next" }` |

A hidden target is `404`, your own is `422` on `target_id`, and a bad reason or type is `422` on
that field, the same as the website.

### Limits

Reports have their own bucket, `throttles::reports`: 10 a minute and 50 a day per fan, enough for
someone cleaning up after a pile-on, not enough to bury the queue. Failed attempts count too, so
probing ids for hidden posts runs out quickly. Past it the answer is `429` with `Retry-After`, and
the website shows Koma's "Too many requests" page.

## Edge cases

The answers from [the rulebook's section 3](rulebook.md#3-edge-cases-and-fallbacks) that aren't
obvious from the above:

| Ask | Blocking and muting | Reports |
|---|---|---|
| Nothing there yet? | Settings → Safety says how to block or mute from a profile | "No reports" says where the flag is; the Proof desk says reports wait there |
| Signed out, suspended, banned? | Guests get the sign-in page; a suspended fan is signed out by `account_guard` and their token answers 401 | The same; a banned fan's things can't be reported (404) because they're already gone |
| Author deleted, removed, blocked? | Hidden by the one rule | Deleted after reporting: stays in the queue with the excerpt. Removed or blocked before: 404 |
| Twice at once? | `ON CONFLICT DO NOTHING`; blocking and following lock both fans' rows in id order | The partial unique index: one open report per fan per thing |
| End of a list, cursor row deleted? | The lists stop at 200 and say so | Your reports use `id < before`, so a deleted row is just a position |
| Long, CJK, right-to-left? | Names and handles as stored | The note is capped at 500 characters, not bytes (500 kanji fit); excerpts render with `dir="auto"` and keep line breaks |
| Time zones? | `since` is a date | Stored in UTC, sent as ISO 8601, shown in the reader's own time zone |
| Rate limited? | 30 a minute, 500 a day | 10 a minute, 50 a day, failures included; `429` with `Retry-After` |
| Old app, new API? | Fields only added | Fields only added; `already` and `message` let any client say the right thing |
| Reduced motion, keyboard, screen readers? | The menu is a disclosure, not an ARIA menu | The sheet is a `<dialog>` (focus trapped, Escape closes, focus returns); reasons are real radio buttons in a fieldset, and the explanation is a polite live region |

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

[`tests/reports.rs`](../tests/reports.rs) checks reports the same way:

- A report keeps whose the thing is and what the reporter saw; a second one says "already".
- The API files the same reports, answers 201 then 200, and lists only the fan's own, by cursor,
  even after the cursor's row is deleted.
- Your own things are refused; missing, removed, banned and blocked things (both ways, web and API)
  are 404; reporting someone you blocked works.
- Guests and suspended fans can't report, on the website or through the API.
- Reasons, types, ids and notes are validated, notes by characters.
- The eleventh report in a minute is a 429 with `Retry-After`.
- The Proof desk is a 404 for fans, a 403 for staff without content moderation, groups and orders
  reports for moderators, never names a reporter, and keeps a deleted post's excerpt.
