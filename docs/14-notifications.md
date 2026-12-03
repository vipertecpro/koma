# Notifications

A fan hears when someone follows them, reacts to or answers what they wrote, names them with an
`@`, and on their 推し's birthday. This chapter explains why Koma stores one row per *group*
("Aiko and 3 others reacted to your post") instead of one per event, how a single upsert keeps
groups right when two events land at once, why every visibility rule is applied when the list is
read rather than when the row is written, and how another track adds a kind.

## 1. What a fan sees

- A **bell** in the header with the number of unread groups ("99+" past 99). Its accessible name
  says the number: "Notifications, 3 unread".
- **`/notifications`**: the latest activity first, twenty at a time with infinite scroll. Each line
  has who did it (the latest fan, plus "and 2 others"), what they did, a short excerpt and how long
  ago. Unread lines are marked with a dot and a tinted background; opening one marks it read.
  "Mark all read" clears the lot.
- **Settings → Notifications**: one switch per kind.

There is no Desk page. Notifications are private to the fan; staff see the posts and comments
behind them through the Desk's own Posts and Comments pages, and nothing a notification shows is
not already there.

## 2. One row per group

```
notifications       (id, user_id, kind, group_key, post_id, comment_id, character_id,
                     seq, read_at, created_at, updated_at)
notification_actors (notification_id, actor_id, created_at)   PRIMARY KEY (notification_id, actor_id)
notification_mutes  (user_id, kind)                            PRIMARY KEY (user_id, kind)
```

A fan with a popular post would otherwise get a hundred rows that all say the same thing. So the
row is the line the fan sees, and the fans who did it live beside it in `notification_actors`,
**one row per fan**: a fan who reacts, takes it back and reacts again still counts once.

What belongs in one group is decided by its **group key**:

| Kind | Group key | Subject |
|---|---|---|
| `follow` | `follow` | none |
| `reaction` | `reaction:post:{post}` or `reaction:comment:{comment}` | the fan's own post or comment |
| `comment` | `comment:{post}` | the fan's own post |
| `reply` | `reply:{thread}` | the fan's own comment that started the thread |
| `mention` | `mention:post:{post}` or `mention:comment:{comment}` | the post or comment that names them |
| `oshi_birthday` | `oshi_birthday:{character}:{year}` | the character |
| `message` | `message:{conversation}` | the conversation (never its name or text) |
| `group_added` | `group_added:{conversation}` | the group the fan was added or invited to |

Two rules make grouping work:

- **One open group per key.** A partial unique index, `(user_id, group_key) WHERE read_at IS
  NULL`, allows at most one *unread* group per key. While it is unread, new events join it. Once
  the fan reads it, the index no longer covers it, so the next event opens a fresh group. Reading
  "Aiko and 3 others reacted" and then seeing "Ren reacted" is exactly what people expect.
- **`seq` orders the list.** It comes from a sequence and is taken again whenever a group gains a
  fan, so a busy group moves to the top. The list pages by `seq` alone, with `(user_id, seq DESC)`
  as its index, which is a keyset cursor that never skips or repeats when groups move: a group that
  moves up while you scroll simply isn't below your cursor any more.

The subject is a real foreign key with `ON DELETE CASCADE`: when a post, comment or character is
deleted, its notifications go too.

## 3. The one way in: `notify`

Everything that tells a fan something goes through one function:

```rust
notifications::notify(recipient_id, &actor, About::PostReaction { post_id }).await?;
```

`About` names what happened and carries its subject; it decides the kind, the group key and the
foreign keys. The call runs inside the caller's transaction, so a reaction that rolls back takes
its notification with it. It is one statement and, if a group came back, one more:

```sql
WITH known AS (
  SELECT 1 FROM notifications n JOIN notification_actors a ON a.notification_id = n.id
  WHERE n.user_id = $recipient AND n.group_key = $key AND n.read_at IS NULL AND a.actor_id = $actor)
INSERT INTO notifications (user_id, kind, group_key, post_id, comment_id, created_at, updated_at)
SELECT $recipient, $kind, $key, $post, $comment, now(), now()
WHERE NOT EXISTS (SELECT 1 FROM known)
  AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = $recipient AND m.kind = $kind)
ON CONFLICT (user_id, group_key) WHERE read_at IS NULL
DO UPDATE SET seq = nextval('notifications_seq'), updated_at = now()
RETURNING id;

INSERT INTO notification_actors (notification_id, actor_id, created_at)
VALUES ($id, $actor, clock_timestamp()) ON CONFLICT DO NOTHING;
```

- **Two events at once** both aim at the same open group; the unique index makes the second one
  an update of the first, never a second group.
- **A fan already in the group** changes nothing (`known`), so taking a reaction back and giving it
  again can't keep pushing a group to the top.
- **A muted kind** is never stored. Turning it back on doesn't bring back what was skipped.
- **Nobody hears about themselves**: the function returns before touching the database.
- **`clock_timestamp()`, not `now()`**, for when a fan joined. `now()` is fixed for the whole
  transaction, so two fans joining inside one (a seed, a test) would tie and "the latest" would be
  a coin toss.

### Who is told what

| Event | Told | Notes |
|---|---|---|
| Follow | the followed fan | Unfollowing doesn't take it back |
| Reaction on a post or comment | its author | Only a **new** reaction; changing ドキドキ to 尊い is not news |
| Comment on a post | the post's author | Top-level comments only |
| Reply in a thread | the fan who started the thread | Not every fan who replied in it (owner decision, below) |
| `@handle` in a post or comment | each named fan, at most 10 | Unknown and banned handles are skipped |
| 推し's birthday | every fan whose 推し it is | Once a year, Japan's date |

### Adding a kind (for other tracks)

1. Add a variant to `About` in `src/actions/notifications.rs` with its subject, and its `kind()`,
   `group_key()` and `subject()` arms.
2. Add the kind to `KINDS` and to both `CHECK` lists in a **new** migration (`ALTER TABLE …
   DROP CONSTRAINT … ADD CONSTRAINT …`), never by editing the original.
3. Add its sentence to `summary()` and an icon to `KIND_ICON` in
   `resources/js/components/Notifications.tsx`; its switch in Settings appears on its own.
4. Call `notify` inside the write's transaction, after the write succeeded.

## 4. Reading: apply the rules late

The tempting design deletes notifications when their post is taken down or their fan is banned.
Koma doesn't, because both can be undone: a moderator restores a post, an appeal lifts a ban. So
rows stay, and the list and the count apply the rules **when they are read**:

- a group whose post or comment staff removed is skipped (and comes back with a restore);
- so is a group about a post the fan couldn't open: its author, or the comment's or its thread's,
  is banned, or a block stands between them and the fan, either way;
- a fan who is banned disappears from the group: from the name shown, from "and N others", and a
  group with nobody left is skipped (birthdays have no fan, so they are kept);
- the filters sit **before** the `LIMIT`, so a page of twenty is twenty visible lines, the same
  lesson as the home feed (chapter 12).

### What a line shows

The **excerpt is only ever the fan's own words**: the post that was reacted to or commented on,
the comment that was replied to. Never the other fan's comment, and never the text of a post that
mentions you, because that post may be a spoiler you haven't reached; the link takes you to the
post, where the spoiler shield (chapter 05) decides as usual. The same goes for a removed reply or
comment: the line says that someone replied, and nothing of what they wrote.

### The unread count

The header shows the count on every page, and the app polls it, so it must be cheap:

```sql
SELECT count(*) FROM (
  SELECT 1 FROM notifications n
  WHERE n.user_id = $1 AND n.read_at IS NULL AND …same visibility rules…
  LIMIT 100) unread
```

It reads the partial index of open groups, never more than a hundred of them, and nobody needs to
know the difference between 140 and 99+. The shared Inertia props carry it as `unread`, so the
bell is right after every navigation without a request of its own.

### Plans a cached statement can use

Both statements were checked with `plan_cache_mode = force_generic_plan`, the plan a prepared
statement settles on after five runs (chapter 11). The list walks `notifications_list_index` for
`(user_id = $1 AND seq < $2)` and stops at 21 rows; each line's latest fan is one step down
`notification_actors_latest_index`. On the showcase data the fan with the most groups reads 335
buffers in 1.1 ms; the count reads `notifications_open_index` with 78 buffers in 0.09 ms.

### Marking read

`POST /notifications/read` with `{id}` marks one, without `id` marks all; both answer with the new
count. The one-row form is `UPDATE … SET read_at = coalesce(read_at, now()) WHERE id = $1 AND
user_id = $fan RETURNING id`: another fan's id, or one that doesn't exist, is a 404 and tells you
nothing about which it was.

## 5. Mentions

`src/actions/mentions.rs` reads `@handle` (or full-width `＠handle`) out of a new post or comment;
`resources/js/lib/hashtags.ts` reads it the same way so the website links exactly what the server
notified. A mention:

- starts the text or follows something that isn't part of a word, so `aiko@koma.test` is not one;
- is nothing inside a web address (`https://example.com/@aiko`);
- is ASCII letters, digits, `_` and `.`, three to thirty of them, with a trailing full stop left to
  the sentence; `@aikoさん` names `aiko`;
- counts once per text, and only the first ten distinct handles are told, so a post can't be used
  to ping a crowd.

Editing a post doesn't notify again. Posts can't be edited yet (chapter 09); when they can, only
handles that weren't there before should be told.

## 6. 推し birthdays

`koma:oshi-birthdays` runs every hour from the scheduler. It finds characters
born today **in Japan** (the fandom's calendar, and the same day everywhere at once) and inserts a
group per fan whose 推し it is. A character born on 29 February is celebrated on the 28th in
common years. The group key carries the year and the insert checks for it even after it was read,
so running it every hour, or twice by accident, tells each fan once.

## 7. Settings

A fan's choices are stored as **opt-outs** in `notification_mutes`: no row means on. New fans and
new kinds need no backfill, and `notify` checks it in the same statement that writes.

## 8. Edge cases (rulebook §3)

| Ask | Answer here |
|---|---|
| Nothing there yet? | `/notifications` says what will show up there and links to the feed; Settings is one link away; a new fan's bell shows no badge |
| Signed out, suspended, banned? | Guests are sent to sign in (web) or get 401 (API); a suspended fan is signed out and their token refused (tested). A banned fan never notifies anyone and disappears from groups already there |
| Author removed or banned? | Read-time filters hide the group before the `LIMIT` and in the count; a restore brings it back. Deleting cascades |
| Two requests at once? | The open-group index turns the second event into an update; a fan already in a group changes nothing; marking read is idempotent |
| End of a list, cursor row deleted? | Keyset on `seq <`; a group that moved up is simply above the cursor, a deleted one isn't there |
| Long, CJK, right-to-left? | Names and excerpts wrap; excerpts are cut at 140 characters (characters, not bytes); handles are ASCII by design, so `@aikoさん` works |
| Rate limited? | `notifications` reads 120 a minute (the app polls the count), `notification-reads` 60 a minute and 2,000 a day, `notification-settings` 30 a minute and 300 a day; the website undoes a switch it couldn't save |
| Old app, new API? | New routes only; `kind` is a string, so an app that doesn't know a new kind can show its `summary` |
| Reduced motion, keyboard, screen readers? | No animation at all; every line is one link with a full sentence; unread is announced in the bell's name, not only shown as a dot; switches are `role="switch"` with `aria-checked` |
| Someone else's notification? | Every query is scoped to the signed-in fan; another fan's id is a 404 (tested) |

## 9. For the app (`/api/v1`, token auth)

| Method | Path | Returns |
|---|---|---|
| GET | `/notifications?before=` | `{notifications, next}`; each has `id, kind, read, at, actor, others, summary, excerpt, post_id, comment_id, character, url` |
| GET | `/notifications/unread` | `{unread}`, capped at 100: the cheap "anything new?" call |
| POST | `/notifications/read` `{id?}` | `{unread}` after marking one (404 if not yours) or all |
| GET | `/notification-settings` | `{settings: [{kind, enabled}]}` |
| PUT | `/notification-settings` `{kind, enabled}` | `{settings}` after the change |

## 10. Seeds and speed

- **Seeds:** `notifications::seed` builds groups from the activity the seed already made: follows
  in the last 30 days, and reactions, comments and replies in the last 14, never a fan's own. A
  group whose latest event is older than two days is read. The showcase seed gives 2,342 groups,
  540 unread; the same seed gives the same rows (tested). The demo fan has a few, unread.
- **Benchmarks:** `notifications` (`/notifications` as the fan with the most groups, 13 of them)
  has a budget of p95 60 ms and 1,000 requests a second; `unread` (`/notifications/unread`) p95
  30 ms and 3,000. On a quiet machine (load 2), results in
  `benchmarks/results/2026-12-03-notifications+unread+saved+tag+home_busy/`:

  | Scenario | req/s | p50 | p95 | p99 |
  |---|--:|--:|--:|--:|
  | notifications | 3,192 | 0.79 ms | 80 ms | 370 ms |
  | unread | 2,275 | 0.44 ms | 108 ms | 480 ms |

  Both beat the throughput budget and miss the p95 one, and the shape says why: half the requests
  finish in under a millisecond and a few wait hundreds. That is a queue, not slow work.

### The rate limiter was the queue

Every throttled route counts requests in the cache store, and `.env` uses the `database` store:
each request updates **one counter row per fan and bucket**. A load test is one fan, so fifty
connections at once all update the same row, and Postgres serializes them with a row lock.
Whoever gets the lock goes on in microseconds; the rest wait their turn, unfairly. Routes without
a throttle (`/saved`, `/tags/{tag}`) don't show it at all: 7,304 and 7,595 requests a second with
p95s of 9.8 and 8.7 ms in the same run.

To prove it, the same scenarios ran with `CACHE_STORE=memory` set in the shell
(`benchmarks/results/2026-12-03-throttled-routes-memory-cache/`): `/notifications` went to 7,122
requests a second with p95 12 ms, and `/home` for the busiest feed from p95 242 ms to 19 ms.

Two things follow. Real traffic is many fans, each well under their limit, so their counters
don't contend; the numbers above are a worst case for one fan. But that worst case is also what a
script does: fifty parallel requests from one account each hold a database connection while they
wait for the lock, which starves everyone else. The fix is a cache store built for counters:
**Redis for the cache in production** is an owner decision, recorded below.

## 11. Waiting on other tracks and the owner

- **Blocking and muting (track B), wired at the merge:** `notify_all` stores nothing from a fan
  the recipient blocked, was blocked by or muted; `page` and `unread` leave out such actors when
  read, so a group that only they joined disappears and the others count is exact.
- **Live updates (track D), wired at the merge:** after a notification commits, a
  `notifications.changed` signal (no payload) goes to the recipient's private channel and the
  header's bell asks `GET /notifications/unread` again. It's best-effort: a signal that can't be
  queued is logged, never fails the follow or reaction that caused it.
- **Messages (track D), wired at the merge:** `message` (one group per conversation) and
  `group_added` (added, or invited when the fan doesn't follow the adder). The conversation is the
  subject, so deleting it deletes them; a fan who has left or was removed no longer sees them; the
  summary never carries a group's name or a message's text. Reading the conversation reads its
  notifications.
- **Clubs, pages and events (track C), wired at the merge:** `club` (a private club's join
  requests, to its owner and moderators; your request approved), `page` (you were added as a
  manager; the page's verification decided, to its owner) and `event` (a new time, a cancellation,
  and the day-before and hour-before reminders from `koma:event-reminders`). They carry no actor,
  so nobody behind a club or page is named, and each has its own mute. The club, page or event is
  the subject: deleting it deletes them, and the bell shows them only while the reader still
  belongs (club requests only to owners and moderators, page lines only to managers) and the
  subject isn't suspended or private to them.
- **Club and page posts (track C):** the bell drops a post line once its club is suspended, or
  private and the reader not a member, or its page suspended. A page's posts aren't hidden by blocks
  between fans, and a mention in one notifies nobody, so the bell never names a page's manager.
- **Phone push** (Firebase) waits for the owner's decision.
- **Owner decisions, with the defaults built:** replies tell only the thread's starter; no Desk
  page; excerpts only of the fan's own words; a muted kind is dropped, not held back; the cache
  (and so the rate limiter) stays on the `database` store until the owner chooses Redis for
  production, which section 10 recommends.
