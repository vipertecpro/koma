# Messages: conversations, requests and groups

Fans write to each other one to one or in small groups. This chapter covers the rules, the three
tables behind them, how a conversation stays live (and what happens when it can't), what the
encryption at rest does and doesn't protect, and what staff may see. It builds on the live
connection from [chapter 22](22-realtime.md).

Everything below lives in `src/actions/messages.rs`. The website's handlers
(`src/http/handlers/messages.rs`), the app's API (`src/http/handlers/api/conversations.rs`) and the
tests all go through those functions, so a rule is written once.

## The rules

| Rule | Why |
|---|---|
| Only a conversation's members may read or write it. Anyone else gets `404`, whether it exists or not. | A `403` would confirm that conversation 812 exists. |
| Writing to someone who doesn't follow you starts a **request**. They see it under Requests and accept or decline. | Anyone can be written to, but nobody's inbox fills with strangers. |
| Until they accept, you can send **three** messages, nothing you send shows as "Seen", no timer can be set, and declining looks exactly like not answering. | Declining shouldn't start a conversation about declining. The test `a_request_waits_after_three_messages_and_declining_reads_the_same` compares the sender's whole page before and after. |
| Someone who can't be messaged gets the same "You can't message that person." whatever the reason. | The reason could be no such handle, banned, suspended, not finished signing up or (after track B) blocked. One answer for all of them doesn't reveal which. |
| A group holds up to **32** people. Followers of the person adding them join at once; anyone else is invited and must accept. | Being added to a group by a stranger is a request too. |
| Admins rename the group, set its timer, add, remove and promote. Anyone can leave. A group always keeps an admin. | The last admin leaving promotes the member who joined first. Demoting the last admin is refused with "Make someone else an admin first." |
| A conversation's timer (off, 24 hours, 7 days) applies to messages sent after it's set. | Changing the timer never rewrites history. |
| Read receipts are one switch per fan, and they're mutual. | With yours off, nobody sees when you've read theirs, and you don't see when they've read yours. |
| Text only, 2,000 characters after cleaning, counted as Unicode code points. | Pictures come with the media track (marked in the composer). |

## Three tables

The migrations are `database/migrations/2026_12_13_090000_create_conversations.rs` and
`2026_12_13_100000_add_request_count_and_client_id_to_messages.rs`, which the review added.

```text
conversations         one row per conversation: kind, encrypted group name, timer, counts,
                      last_message_id
conversation_members  one row per person in it: role, status, read position, unread count,
                      activity_id
messages              text (encrypted) or a small event such as "renamed the group"
```

A few choices are worth explaining.

**Nobody's membership row is deleted.** Leaving, declining and removal are statuses (`active`,
`request`, `declined`, `left`, `removed`). A person can be re-added, and staff can see who was in a
conversation and when.

**A direct conversation has a `direct_key`.** It's `"lower id:higher id"`, with a unique partial
index. Two people only ever have one conversation, and two fans writing to each other at the same
moment can't create two: the second insert hits the index (`ON CONFLICT DO NOTHING`) and reads
the first.

**Every member row carries `activity_id`.** This is the id of the newest message they can see. The
inbox is one range of the index `(user_id, status, activity_id DESC, conversation_id DESC)`, so
listing conversations never sorts. The same value is the keyset cursor for "older
conversations".

**Two read positions.** `read_message_id` is private and drives your unread count.
`seen_message_id` is what others see as "Seen". It only moves while you've accepted and have
receipts on, so reading a request never tells the sender.

**`visible_from` hides history from new members.** Someone added to a group sees what's said from
then on, not what was said before.

**Events carry ids only.** A rename is stored as `{"type":"renamed"}` and a removal as
`{"type":"removed","target":42}`. Descriptions are written when the page is drawn, so a person's
new display name shows everywhere and no text is stored outside an encrypted body. Accepting a
one-to-one request leaves `{"type":"accepted"}`, so the sender sees "Aki accepted the request" in
the thread.

**The request cap is a stored number.** `waiting_sent` on the sender's member row counts what they
sent while the other person hadn't accepted. Counting live rows instead would let a disappearing
timer, or the sweep, reset the cap. That's also why no timer can be set until the request is
accepted: "You can set a timer once they accept your request."

## Races, settled by the database

Every write that changes a conversation first takes its row lock (`SELECT … FOR UPDATE` in
`lock()`), then checks membership again inside the transaction. Two admins removing each other,
or a message arriving as its sender is removed, each resolve one way. Locks are always taken in
the same order, so two writes can't wait on each other: the conversation first, then member rows.
Marking read locks only the reader's own row. The sweep locks the conversations it touched in id
order before recounting them.

**Retrying a send is safe.** A phone that loses the answer to a send can't tell whether the message
was stored. So the composer and the API send a `client_id` (up to 64 characters, a UUID on the
website), and a unique index on `(conversation_id, user_id, client_id)` makes a repeat return the
message already stored instead of storing it twice. The website makes a new id whenever the text
changes, so two identical messages typed one after the other still both send. The test
`the_request_cap_holds_through_timers_and_retries` sends the same id twice through the API.

Starting a one-to-one conversation (creating it, accepting a declined request again and sending the
first message) is one transaction, so a failure leaves nothing half made.

Holding the lock while inserting has a second benefit: **within a conversation, message ids commit
in order.** That makes "everything after message 9,120" a safe cursor. A message with a lower id
can't commit after one with a higher id in the same conversation, so a client catching up never
skips one.

## Live, and without a live connection

Signals follow [chapter 22](22-realtime.md): each one goes to the private channel of every person
who should hear it, computed when it's sent, and carries ids only.

| Signal | To | Payload |
|---|---|---|
| `message.sent` | Other members, accepted or not | `conversation_id`, `message_id` |
| `conversation.seen` | Accepted members with receipts on | `conversation_id`, `user_id`, `message_id` |
| `conversation.read` | The reader's own other tabs and devices | `conversation_id`, `unread` totals |
| `conversation.typing` | Other accepted members (sent immediately, not queued) | `conversation_id`, `user_id` |
| `conversation.added` / `.updated` / `.removed` | The people concerned | `conversation_id` |

The page never trusts the signal for content. A `message.sent` makes the conversation page ask the
server for everything after the last message it holds:

```text
GET /messages/7?after=9120          (website, as an Inertia partial reload)
GET /api/v1/conversations/7?after=9120   (app)
```

The answer has up to 100 newer messages, oldest first. When more are waiting, `more` is `true` and
the client loads the newest page instead, rather than stitching hundreds together.

Two reloads can overlap: a catch-up still in flight when the fan scrolls back for older messages,
say. So each answer says what it is. A conversation's `window` is `newest`, `before` or `after`,
and the inbox's `continues` says whether it carries on the pages already shown. The page folds the
answer in by what it says, not by which request it thinks it sent.

The same catch-up runs whenever the client may have missed something:

- **The socket reconnects.** The client backs off with jitter (chapter 22). When its state
  returns to `connected`, the page catches up by cursor.
- **The tab comes back** after more than three seconds away (`useResume`).
- **There's no socket at all.** Realtime is off, the server is down, a network blocks
  WebSockets, or the fan's channel couldn't be signed (`useSubscribed` in chapter 22). The
  conversation page catches up every 10 seconds, the inbox reloads its first page every 20, and
  the header badge asks the pulse every 30, each only while the tab is visible. Sending, reading
  and every setting work with plain requests, so the website works without a live connection, only
  less instantly.

Background refreshes that fail stay quiet (`quietly` in `resources/js/messages.ts`). The page keeps
what it shows and tries again on the next tick, rather than covering it with an error. One answer
isn't quiet: a `404` means the fan is no longer in the conversation, so the page goes to the inbox.

**Reading needs eyes.** The conversation page marks messages read only while the tab is visible and
the foot of the thread is on screen. A fan scrolled back through history, or with the tab in the
background, keeps their unread count. A mark that fails is tried again five seconds later.

### The pulse

A client without a live connection needs a cheap way to ask "has anything changed?":

```text
GET /api/v1/conversations/pulse   →   { "version": "48211.12.1.3.1", "unread": { "inbox": 3, "requests": 1 } }
```

`version` is computed from the fan's own membership rows: the sum of their `activity_id`s, how
many conversations and requests they have, and the unread totals. Any new message, join, leave,
new request, answered request or read moves it. That's one index range and no joins. The app
keeps the last version it saw, and reloads the first page of its list only when the version
differs.

A `max(activity_id)` would be cheaper, but it can miss things. Across *different* conversations,
ids don't commit in order, and a message with a lower id committing late wouldn't move the
maximum. A sum always moves.

## Unread counts

`unread_count` is stored per member and kept exact by the statements that change it. A send adds
one for everyone but the sender. A read recounts what's left after the new position, which
handles disappearing messages and reading out of order. The sweep recounts the conversations it
touched.

The badge on every signed-in page sums the rows of a partial index
(`WHERE unread_count > 0 AND status IN ('active','request')`), so a fan with a thousand quiet
conversations reads only the few with something new. Requests count as one each, not per
message.

An invitation to a group stays one invitation until it's accepted. The group's chatter doesn't
raise its count, move it up the requests list or signal the invited person; its preview stays "Kai
started the group" (or "added you"). After accepting, the count covers what was said since the
invitation.

A banned fan's texts are hidden at read time, so they're left out of previews, unread counts and
the recount after a read as well. Unbanning brings them back everywhere at once.

## Disappearing messages

When a conversation's timer is on, each message is stored with
`expires_at = now() + disappear_after`. Two things make it disappear:

1. **Reading hides it at once.** Every query filters `expires_at > now()`, so an expired message is
   gone from pages, previews and the API the moment its time is up.
2. **`koma:sweep-messages` deletes it** every minute (`src/console/mod.rs`). It works in batches of
   1,000 with `FOR UPDATE SKIP LOCKED`, so two sweeps never fight. It then puts the touched
   conversations' counts, last message and unread numbers right.

The test `disappearing_messages_hide_when_due_and_the_sweep_deletes_them` moves time forward and
checks both.

One exception: **a reported message waits for its decision.** The sweep skips any message with an
open report (`reported_messages`), so staff can still read it after its time is up; members can't,
since every query still filters `expires_at`. Once the report is decided the view drops it and the
next sweep deletes it.

## Encryption at rest: what it protects, honestly

Message bodies and group names are encrypted with the app key (`APP_KEY`, AES-256 through
`laravel::crypt`) before they reach the database. The model fields are
`Option<Encrypted<String>>`, and the raw-SQL paths call `crypt::encrypt_string` themselves. The
test `bodies_and_group_names_are_encrypted_at_rest` reads the table directly to make sure.

**This is not end-to-end encryption.** The server decrypts every message to show it, so anyone
who controls the running server can read messages.

| Threat | Protected? |
|---|---|
| A database dump, backup or replica leaks | **Yes.** Without the app key, bodies are ciphertext. |
| Someone with read access to the database only (an analytics role, a support query) | **Yes**, for bodies and group names. Who talked to whom, and when, is visible. |
| Bodies ending up in logs | **Yes.** Signals and events carry ids, and bodies are never logged. |
| An attacker with the server and its `.env` | **No.** They hold the key. |
| Koma's own staff with production access | **No**, technically. In the product, The Desk shows only reported messages, one at a time, audited (below). |
| A court order to the operator | **No.** The operator can decrypt. |

End-to-end encryption would need keys on every device, a way to add a new phone, and a different
answer for reports (staff could only see what a reporter forwards). That's a project of its own,
and the owner's call.

**Rotating the key.** Put the old key in `APP_PREVIOUS_KEYS` and set a new `APP_KEY`. Everything
still decrypts, because old values are tried with previous keys. Then run:

```bash
scripts/db.sh koma:reencrypt-messages
```

It walks messages and conversations in batches of 500, re-encrypts what's still under a previous
key, and prints the count. **Only when it reports 0 may the old key come out of
`APP_PREVIOUS_KEYS`.** A message body no key can open shows as "This message can't be shown."
instead of breaking the page. A *group name* no key can open is worse today: the conversation's
routes load it through the model, which can't decrypt it, so that group's pages and its Desk page
answer `500`, and the re-encrypt command stops at it. Retiring a key early is an operator mistake,
but the code should survive it; this is open (review finding S8, below).

## The Desk: who talked, never what (A13)

`/desk/conversations` lists conversations newest first, filterable by a participant's handle. It
shows the kind, up to four participants, member and message counts, dates, and how many messages
were reported. The detail page adds each member's role, status, who invited them, and when they
joined and left. **There are no bodies on either page.**

- Both pages need `conversations.view` (owner, admin, moderator). Support staff get `403`; fans
  get `404` like the rest of The Desk. Opening a conversation writes `conversation.viewed` to the
  audit log, inside the same transaction as the read.
- The list is audited too, because who-talked-to-whom is the private part. Searching by a handle
  writes `conversations.searched` with that fan as its subject; paging the unfiltered list writes
  `conversations.listed`.
- A reported message's text is shown one at a time, to staff who also hold
  `messages.read_reported`. It's fetched with `POST` (and the moderation throttle), never stored in
  the page props, the session or the browser's history. Each reveal writes
  `message.read_reported` to the audit log before the text is returned. A message that isn't
  reported, isn't in that conversation, is an event, or has already disappeared answers `404`.

**Reports are track B's**, wired at the merge. `reported_messages(message_id, first_reported_at,
reports_count)` is a view over **open** reports of kind `message` (migration
`2026_12_15_090000`), and `reports::file` calls `conversation_desk::reportable(message_id,
reporter)` to check that the reporter could see the message. The chat shows a flag beside other
fans' messages that opens the report sheet (chapter 16).

**Blocks are track B's too.** Neither fan finds the other to message or among contacts; neither can
write in their direct conversation (`404`) or accept a request across the block, and such a request
leaves the requests list, the badge and the pulse. The direct conversation stays in both inboxes
with its past, marked `closed` with no reason given, so neither client offers a composer.

In a group both stay, and **each one's messages are hidden from the other, both ways**: neither
sees the other's text on the page or as the inbox preview, counts it unread, gets its
`message.sent` signal or its bell line, or can report it. Typing and receipts don't pass between
them either, in the signal or in the conversation's `seen` list. Of the two rules that keep the
page, the count and the signals in step, this is the safer: the person who blocked never reads the
one they blocked, and the hiding is done in SQL, not by the clients. Events ("Ren renamed the
group", "Ren left") still show to everyone, because they describe the group both are in, so
`conversation.updated` reaches every member and titles and member lists stay right. Blocking or
unblocking recounts the pair's unread numbers in the groups they share, so what they'd already
sent each other leaves the count, or comes back to it.

## The app's API

All under `/api/v1` with the phone's token. Every route that names a conversation answers `404`
to non-members.

| Method and path | What it returns |
|---|---|
| `GET /conversations?folder=inbox\|requests&before=` | A page of the inbox or requests: cards with title, people, last message preview, unread count; `next` cursor; `unread` totals; `read_receipts` |
| `GET /conversations/pulse` | `version` and `unread` totals (see "The pulse") |
| `POST /conversations` | Starts a direct conversation (`to`, `body`, optional `client_id`) or a group (`name`, `handles[]`); returns the conversation |
| `GET /conversations/{id}?before=` | The conversation: members, `people`, timer, `send_block`, `closed`, a page of messages, `next`, `seen`, `read_message_id` |
| `GET /conversations/{id}?after=` | The same, carrying only messages after the cursor; `more` when there are over 100 |
| `PUT /conversations/{id}` | Renames (`name`) or sets the timer (`disappearing`: `off`, `day`, `week`); returns the conversation |
| `POST /conversations/{id}/messages` | Sends `body`, with an optional `client_id`; returns the message's `id`. A repeat with the same `client_id` returns the first one's |
| `POST /conversations/{id}/read` | Marks read up to `message_id`; returns the conversation's remaining `unread` |
| `POST /conversations/{id}/typing` | `204`; tells the others for a few seconds |
| `POST /conversations/{id}/acceptance` | Accepts a request or invitation; returns the conversation |
| `DELETE /conversations/{id}/acceptance` | Declines, quietly; `204` |
| `POST /conversations/{id}/members` | Adds `handles[]` (admins); returns the conversation |
| `PUT /conversations/{id}/members/{handle}` | Sets `role` (`admin` or `member`); `204` |
| `DELETE /conversations/{id}/members/{handle}` | Removes someone, or leaves when it's you; `204` |
| `GET /contacts` | People you follow who can be messaged, and the composer's `limits` |
| `PUT /me/read-receipts` | Turns receipts on or off (`on`); returns `read_receipts` |

Fields are only ever added within v1 (`people` and `more` arrived with the catch-up, `window`,
`continues` and `client_id` with the review, `closed` with the A-B-G merge gate), so an older app keeps working. A native app with no socket polls the pulse while it's in the foreground, and
asks it again on resume. When the version changes, it reloads the list or catches the open
conversation up by cursor.

## Throttles

Each write has its own bucket in `src/routes/throttles.rs`, sized to what a person does by hand.
API buckets count per fan.

| Bucket | Limit |
|---|---|
| `messages` (sending) | 30 a minute, 2,000 a day |
| `conversations` (starting one) | 10 a minute, 100 a day |
| `conversation_changes` (accept, decline, settings, members, receipts) | 30 a minute, 500 a day |
| `message_reads` | 120 a minute |
| `typing` | 30 a minute |
| New requests, per sender (in the action, counting people) | 10 an hour, 30 a day, spent atomically |

A `429` carries `Retry-After`. The website turns it into a sentence by the form or button that
was refused ("Try again in 20 seconds") instead of an error dialog (`tooFast` in
`resources/js/messages.ts`): the composer, accepting and declining, and every control on the
settings page. The app waits and retries, with the same `client_id` for a send.

## Edge cases and fallbacks

The rulebook's section 3, answered for messages. Obvious answers are left out.

| Case | What happens |
|---|---|
| Empty inbox, empty requests, empty conversation | Each has its own empty state, with what to do next ("Message someone"). A conversation whose messages have all disappeared says so. |
| End of a list | "That's everything" under the inbox, "The start of your conversation" above the first message. Cursors are ids, so a deleted cursor row (a disappeared message, a conversation you left) still pages correctly. |
| Author deletes their account | `messages.user_id` becomes null (`ON DELETE SET NULL`); their messages stay, written by "Someone". |
| Author banned | Their texts are hidden from everyone at read time (events stay, so the history makes sense). Unbanning brings them back. |
| Author suspended | Their messages stay. They can't be messaged meanwhile, and their own session and tokens stop answering. |
| Removed from a group | The page you have open is sent to the inbox by `conversation.removed`. Every route then answers `404`, and you no longer get signals. |
| Very long text, CJK, emoji, right to left | Capped at 2,000 code points on the server; the composer counts the same way. Balloons and previews use `dir="auto"`. The demo data includes Japanese, Arabic and emoji lines. |
| Time zones | Stored as UTC `timestamptz`; shown in the reader's own zone by the browser. |
| The live connection is down | See "Live, and without a live connection". Nothing is lost, only delayed. |
| The answer to a send is lost | The client sends again with the same `client_id` and gets the stored message back. |
| A request is declined | The sender's page, list and counts stay exactly as before. They can't set a timer, and their three messages stay three even if they disappear. |
| Someone accepts a request | The sender sees "… accepted the request" in the thread, and receipts and timers become available. |
| Invited to a busy group | One invitation with one unread, until accepted. |
| Scrolled up, or the tab hidden | Nothing is marked read until the foot of the thread is on screen in a visible tab. |
| An invalid body to a conversation you aren't in | `422`, because the form is checked before membership; a missing conversation answers `404`. Ids are sequential, so this tells nobody more than counting would. Kept, and listed as open. |
| Reduced motion | Balloon, burst and inbox entrances and the typing dots are animations. All stop under `prefers-reduced-motion` and under Koma's own reduced-motion setting, through the global block in `components.css`. |
| Screen readers and keyboards | The thread is a `role="log"`, so new messages are announced. Typing is a `role="status"`. Unread counts have text ("Unread: 3"). Enter sends; Shift+Enter starts a new line; IME composition never sends early. |
| Pending owner decision: encryption at rest | Applied by default (on). See "Encryption at rest". |

## Hooks for other tracks

| Marker | Where | For | Status |
|---|---|---|---|
| `// track B: block filter goes here` | `reachable()`, `send_clean()`, `contacts()` in `src/actions/messages.rs` | Blocking: a blocked person reads as unreachable, can't send in a direct conversation, and isn't offered as a contact | Wired at the A-B-D merge |
| `// track B: block filter goes here` | `audience()`, the receipt watchers in `read()`, `accept()` and the requests list in `list()` | Blocking in groups and requests: no typing, receipts or signals between a blocked pair, no accepting a blocked sender's request, and their requests hidden (Fable merge gate M10) | Wired at the A-B-D merge |
| `reported_messages` view, `conversation_desk::reportable()` | Migration; `src/actions/conversation_desk.rs` | Reporting a message | Wired at the A-B-D merge |
| `{/* track B: report a message goes here */}` | `resources/js/pages/Messages/Show.tsx` | The report action on a message | Wired at the A-B-D merge |
| `// track A: notification goes here` | `create_group()`, `send_clean()`, `add_members()` | Notifications when the app is closed | Wired at the A-B-D merge |
| `{/* media track: pictures in messages go here */}` | The composer in `Show.tsx` | Pictures | Waiting for the media track |

## Seed data

`scripts/db.sh koma:seed` (both profiles) runs `src/seeding/messages.rs` after comments. The demo
account (`demo@koma.test`) gets:

- a 400-message conversation to page back through, with two unread;
- a conversation with 24-hour disappearing messages;
- a group it runs;
- a request from someone it doesn't follow;
- an invitation to a group it hasn't joined.

About one conversation is created for every eight fans, one in ten of them a group. Generation is
deterministic from the seed. Ciphertexts differ between runs, because each encryption uses a fresh
IV, but the text inside is the same.

## What it costs

Measured with `benchmarks/run.sh` against the dev data, signed in as the demo account. Results are
in `benchmarks/results/`.

| Scenario | Request | req/s | p95 ms | Budget |
|---|---|--:|--:|---|
| `messages_inbox` | `GET /messages` | 8,504 | 7.3 | p95 ≤ 40 ms, ≥ 1,500 req/s |
| `conversation` | `GET /messages/{demo's longest}` | 5,340 | 13.4 | p95 ≤ 50 ms, ≥ 1,000 req/s |
| `messages_pulse` | `GET /messages/pulse` | 14,706 | 5.0 | p95 ≤ 25 ms, ≥ 3,000 req/s |
| `channel_auth` | `POST /broadcasting/auth` | 21,694 | 2.9 | Retired: grants now have a bucket (chapter 22) |

Release build, 50 connections, median of three 10-second runs, on an Apple M5 that was busy
with other work (load average 15), measured again after the review's fixes
(`benchmarks/results/2026-12-03-…-2/`; the first run is kept beside it). The conversation page decrypts 30 messages per request, and
that's most of the difference between it and the inbox.

Signed-in pages carry the cost of a session lookup and the shared props on every request, which is
why their budgets sit above the anonymous pages'. The pulse is the request a page without a live
connection repeats, so its budget is the tightest of the three.

## Review findings left open

The first review (Fable) found five things that should change before release and many smaller
ones. All were fixed except these:

| Finding | Why it's open |
|---|---|
| S6: an invalid body answers `422` to a non-member of an existing conversation, `404` for a missing one | Ids are sequential, so it reveals nothing counting wouldn't. Checking membership first means validating by hand in every write handler. |
| S8: a group name no key opens answers `500` (above) | Needs the conversation model to load the name as raw text and decrypt leniently, and the re-encrypt command to skip and count. Only reachable by retiring a key before the command reports 0. |
| S12: a socket stays subscribed after a ban or sign-out until it closes | Reverb can't revoke a subscription. Signals carry ids only (chapter 22). |
| A seeded random pair can have both members active without a follow | That's a request that was accepted, which is legitimate data. |
