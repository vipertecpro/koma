# Events

Fans already talk about episodes. Events get them in the same room, or the same stream, at the
same time: a finale watch party, a society meetup, a cosplay day in the park. This chapter builds
events hosted by a fan, a club or a page, with going and interested answers, a capacity, a place
that can be kept for the people going, and reminders the phone app schedules itself. Two ideas are
new. A time means nothing without its zone. And a count that a crowd updates at once has to be
settled by the database, not by the code that reads it first.

## Two tables

`events` holds the event, and `event_rsvps` holds one row per fan who answered:

| Column | What it holds |
|---|---|
| `user_id` | The fan who made it. For a club's or page's event, fans never see who. |
| `club_id`, `page_id` | The host, if it's a club or a page. A check allows one at most. |
| `kind` | `screening`, `meetup`, `cosplay` or `other` |
| `online` | Online events have an optional `link`; in-person ones a `city`, `venue` and `address` |
| `starts_at`, `ends_at` | UTC, as `timestamp` columns |
| `time_zone` | The host's IANA zone, such as `Asia/Tokyo` |
| `where_for_going` | Keep the venue, address and link for people going |
| `capacity` | How many can go, or none for no limit |
| `going_count`, `interested_count` | Kept by the answers, never counted on read |
| `cancelled_at`, `suspended_at` | The host called it off; staff took it down |

The checks carry the rules the code also checks, so a bug or a hand-written `UPDATE` can't break
them. `events_place` says an online event has no city, venue or address, and an in-person one has
a city and no link. `events_link_https` allows `https://` links only. `events_times` says an event
ends after it starts and lasts a week at most. That last rule also helps the upcoming list: nothing
that started more than a week ago can still be running, so the list's index scan has a floor.

`event_rsvps` has `(event_id, user_id)` as its primary key, so a fan has one answer per event, and
`status` is `going` or `interested`. `remind` says whether the app should remind them; left out,
it keeps what the fan chose before (on by default for a first answer).

## Who may do what

| | Anyone | Fan | Host team | Staff |
|---|---|---|---|---|
| Read the event | yes | yes | yes | yes, even suspended |
| See the venue, address and link when kept for people going | | if going | yes | yes |
| See who's going | | if going | yes | yes |
| Answer going or interested | | yes | yes | |
| Edit, cancel | | | yes | |
| Suspend, lift | | | | content.moderate |

The host team is the fan who made a fan's event, a club's owner and moderators, or a page's
managers. A club's owner can edit an event a moderator made, and a moderator who steps down loses
it, because the team is worked out from the club, not from `user_id`.

Reading follows the host. A private club's events are for its members, and a suspended club's
are gone. A page's events are gone while the page is suspended. A banned fan's own events go with
them. All of it is decided in one place, `Row::visible` in
[`src/actions/events.rs`](../src/actions/events.rs), on rows loaded by one query (`hydrate`). Lists
filter in SQL first so a page of results stays full, and `hydrate` checks again, so a list query
that forgets a rule still can't leak an event.

## Times have zones

A host in Tokyo types "21:00". Without the zone, that's nine different moments around the world.
The form sends the wall clock and the zone side by side, as an `<input type="datetime-local">`
gives it (`2026-12-20T21:00`) and a zone picked from the browser's own list:

```rust
let wall = |text: &str| civil::DateTime::strptime(LOCAL, text).and_then(|at| at.in_tz(&form.time_zone));
let Ok(starts) = wall(&form.starts) else {
    invalid!(starts => "That start time doesn't exist.");
};
```

`civil::DateTime` is jiff's clock-on-the-wall type; `in_tz` pins it to the zone, and `timestamp()`
gives the moment in UTC, which is what's stored. The zone is validated by the `timezone` rule
before this runs, so `Mars/Olympus` never reaches it.

Two wall-clock times are awkward. When clocks spring forward, 02:30 doesn't exist; when they fall
back, 01:30 happens twice. jiff's `in_tz` uses the "compatible" rule, the same one browsers and
most calendars use: a missing time moves forward by the gap (02:30 becomes 03:30), and a repeated
time takes the first one. The edit form gets the time back as the host's wall clock
(`starts_local`), so the host sees what they typed.

### Showing it to the reader

[`EventTime`](../resources/js/components/EventTime.tsx) formats the UTC moment in the reader's own
zone, from `Intl.DateTimeFormat().resolvedOptions().timeZone`, and labels it "your time". When the
host's clock reads differently it adds that too, "21:00–23:00 in Tokyo", so "doors at nine" still
makes sense to someone in London.

Some browsers say nothing useful: locked-down machines report `UTC` or `Etc/GMT`, and a few report
nothing at all. A UTC time is a sum the reader has to do. So when the zone is empty, `UTC` or
`Etc/*`, the event shows Japan time and India time instead, labelled JST and IST: the two zones
most of Koma's fans are in.

### The server's zone is not UTC

The columns are `timestamp`, without a zone: the app binds jiff `Timestamp`s as UTC wall clocks.
Postgres's `now()` is a `timestamptz`. Compare the two and Postgres turns the `timestamp` into a
`timestamptz` using the **session's** `TimeZone` setting. On a server set to UTC that's harmless.
On a developer's machine whose Postgres says `Asia/Kolkata`, `ends_at > now()` reads every stored
time as Indian time, and an event vanishes from the list five and a half hours before it ends.

So every comparison in `actions/events.rs` binds the app's clock instead:

```rust
let now = laravel::now().timestamp();
db::query!("... WHERE e.ends_at > {now} ...")
```

Both sides are now UTC `timestamp`s, and the server's setting doesn't matter. The seeder, which
works in SQL, uses `now() AT TIME ZONE 'UTC'` for the same reason. A test sets an event that ends
in two hours UTC and checks it's still listed; on a server in India the old query failed it.

## Answers and the capacity

Going and interested change two counters and, for a capped event, have to respect the capacity.
Read the count, compare, then write, and two fans tapping "Going" for the last place both get it.
The answer runs in a transaction that settles it in the database:

1. `SELECT ... FOR UPDATE` locks the event's row. Answers to one event now queue up; answers to
   different events don't wait for each other.
2. The fan's old answer is read, and `moves(old, new)` works out how each count changes: going to
   interested is `(-1, +1)`, the same answer again is `(0, 0)`.
3. One `UPDATE` moves both counts, with the capacity in its `WHERE`:

   ```sql
   UPDATE events SET going_count = going_count + {going}, interested_count = interested_count + {interested}
   WHERE id = {event_id} AND ({going} <= 0 OR capacity IS NULL OR going_count < capacity)
   ```

   No row updated means it's full: the fan is told so and can mark themselves interested.
4. The answer is upserted with `ON CONFLICT (event_id, user_id) DO UPDATE`.

A double tap sends the same answer twice and the second changes no count. Taking an answer back
deletes the row with `RETURNING status` and moves the counts by what was there, so withdrawing
twice also counts once.

A host can lower the capacity below the number going. Nobody is turned away; the event reads as
full, and a fan who steps down to interested can't step back up until a place frees. Removing
people who said yes would be a worse surprise than a crowded room.

## The place, kept for people going

An in-person event's city is public, because fans need it to decide. With `where_for_going` set,
the venue and address, or an online event's link, are for the people going and the host team. The
rule is applied when the response is built (`find`), not in React:

```rust
let insider = going || manages || staff;
let place_hidden = row.where_for_going && !insider;
venue: if place_hidden { None } else { row.venue.clone() },
```

The page's props, which anyone can read in the HTML, simply don't contain the address. A test asks
for the event as a guest, as an outsider and through the API, and checks the response body doesn't
mention the street at all. Interested isn't going: an interested fan sees the city only.

## Cancelled and suspended

The host cancels; staff suspend. A **cancelled** event stays readable, marked as cancelled, so
someone who saved the link finds out what happened. It takes no answers and drops out of lists
and reminders; the answers stay, so its counts still say how many were coming. A cancelled or
finished event can't be edited. A **suspended** event is gone for everyone but staff, its hosts
included, until it's lifted. Suspending and lifting write `event.suspended` and
`event.unsuspended` to the audit log inside the same transaction as the change.

## Reminders, scheduled by the phone

The app doesn't need the bell to remind a fan:
both iOS and Android can schedule local notifications on the phone, which fire with no network.
So the API hands the app everything it needs to keep its schedule right:

```
GET /api/v1/me/events
{ "data": [ { ...event, "remind": true,
              "reminders": [ { "key": "event-42-day_before-1797771600", "kind": "day_before", "at": "..." },
                             { "key": "event-42-hour_before-1797771600", "kind": "hour_before", "at": "..." } ] } ] }
```

The list is every event the fan answered in the next 90 days that isn't cancelled, suspended or
over. The app reconciles: it schedules keys it hasn't seen, and cancels scheduled keys that are no
longer in the list. That one rule covers every change. A cancelled event drops out of the list.
A withdrawn answer drops out. Reminders switched off send `reminders: []`. A moved event gets new
keys, because the start time is part of the key, so the old reminders are cancelled and new ones
scheduled. A reminder whose time has passed isn't sent at all.

The website's reminder switch sets the same `remind` flag. Since the merge with track A, the
bell carries the website's reminders: `koma:event-reminders` runs every five minutes and sends each
fan who answered with reminders on one "starts within a day" and one "starts within the hour" line,
keyed like the app's so each is sent once, even after it's read. A new time or a cancellation
tells everyone who answered, except the host, the same way. These lines name no actor.

Since the merge with track D, an answer or a withdrawal sends the event's counts
(`events.counts`: going, interested, full) to the host and to up to 1,000 fans who answered, on
their private channels, and an open event page updates in place. It's best-effort, as every signal
is: one that can't be queued is logged.

## Browsing

`/events` lists what hasn't ended yet, soonest first, by kind (screenings, meetups, cosplay,
other) and by online or in person. "Yours" lists the events you answered. The cursor is the last
event's start in seconds and its id, `1797771600:42`, and the next page is everything after it:

```sql
WHERE e.suspended_at IS NULL AND e.cancelled_at IS NULL
  AND e.starts_at > {now} - interval '7 days' AND e.ends_at > {now}
  AND (e.starts_at, e.id) > ({after_at}, {after_id})
ORDER BY e.starts_at, e.id LIMIT 25
```

`events_upcoming_index` is on `(starts_at, id)` for rows that aren't suspended or cancelled, so
the scan starts a week back and stops after 25 matches. The filters use the comma-string trick
from chapter 19 (`kind = ANY(string_to_array({kinds}, ','))`), because a Rust `Vec` doesn't bind
as a Postgres array. A cursor that doesn't parse is the first page.

A club's and a page's own pages show their next three events, with "Put one up" for the people
who run them, which opens the form with the host already picked.

## The Desk

`/desk/events` lists every event newest first, with tabs for upcoming, past, cancelled and
suspended, and a title search on a trigram index. An event's Desk page shows everything: both
times (UTC and the host's clock), the private venue, address and link, who made it, and who's
going. Both pages need `content.moderate`; support staff get 403, and fans don't learn the Desk
exists. Reporting events is track B's work. Suspending and lifting check rank as clubs and pages
do: staff must outrank the event's author and can't act on their own event.

## Edge cases and fallbacks

The rulebook's checklist, answered for events:

- **Nothing there yet.** No events: the list offers "Put up an event", and a filtered list
  suggests another kind. "Yours" explains how events get there. An event with nobody going says
  so to the host. A club or page with nothing planned shows the "Put one up" link to its team and
  nothing to anyone else.
- **Signed out, suspended, banned.** Visitors read events and lists; answering sends them to sign
  in. A suspended or banned fan is signed out by `account_guard` and their token answers 401. A test
  tries every write and every API route as a guest and as a suspended fan, on another fan's event
  and on their own. A banned host's events disappear; a banned fan's answer stays in the count
  but drops out of the going list, as with club members.
- **Removed or blocked.** A suspended club, page or event takes its events with it, for its hosts
  too. Since the merge with track B, the going list leaves out anyone on the other side of a block
  from the reader, and a fan can't answer a fan-hosted event across a block (`404`, as the event
  page itself).
- **Twice at once.** Answers lock the event's row; the capacity is in the `UPDATE`'s `WHERE`; the
  answer is one upserted row; cancelling is `WHERE cancelled_at IS NULL`; suspending is
  `WHERE suspended_at IS NULL`. A second click changes nothing.
- **End of a list.** Keyset cursors throughout. An event that ends or is cancelled between pages
  simply isn't on the next one, and nothing is skipped, because the cursor is a position, not an
  offset.
- **Long or unusual input.** Titles are 3 to 100 characters after cleaning, counted in characters,
  so Japanese titles get the same room as English ones. Descriptions keep their line breaks and
  are cleaned like posts. Long words wrap. Links must be `https://`, with no spaces, 300
  characters at most, and are shown with `rel="nofollow ugc noopener noreferrer"`.
- **Time zones.** Stored in UTC with the host's zone. Shown in the reader's zone, in JST and IST
  when the browser gives no real zone, with the host's clock beside it when it differs. Daylight
  saving gaps move forward. Comparisons bind the app's clock, so the database server's own zone
  can't shift them.
- **Outside services.** None. Links are shown, never fetched, so there is no preview to fail or
  to be used for server-side request forgery.
- **Rate limits.** `event-starts` (3 a minute, 10 a day, and at most 20 upcoming events per fan)
  and `event-actions` (30 a minute, 600 a day) for answers, edits and cancelling. Each answers 429
  with `Retry-After`.
- **Expired token, no network.** The app gets 401 and signs in again. Answers are `PUT` and
  `DELETE`, so a retry lands in the same place. Reminders are local notifications, so they fire
  with no network at all.
- **Old app, new API.** Every event endpoint is new; nothing that existed changed shape.
- **Decisions waiting for the owner.** Applied defaults: the going list is for the host team,
  people going and staff; the maker isn't added as going (that would reveal who runs a page);
  a cancelled event stays readable; lowering the capacity removes nobody; the kept-back place
  covers venue, address and link together; reminders are a day and an hour before.
- **Accessibility.** The answer buttons use `aria-pressed`. The kind and format pickers are radio
  groups with legends. Times are `<time datetime>` elements. Icons in the event's facts have
  screen-reader labels ("When", "Where"). Cancelling asks first, in the page, not in a pop-up. All
  colours come from the design tokens, so light and dark both work, and the "Going" pop goes
  through `pop` from `@koma/ui`, which honours both reduced-motion switches.

## Seeding events

`koma:seed` makes fourteen hand-written events, all invented, across seven time zones: watch
parties and a sakuga breakdown run by clubs, a premiere and a midnight screening run by pages, a
karaoke night, a society meetup that's full, a private club's retro night, a cosplay day, a
cancelled Q&A, a suspended "free episodes" marathon and one that happened three weeks ago. Then fans'
own events (40 on the dev seed, up to 4,000 on the showcase) spread over the next six
months in nine zones, named after shows in the catalogue. Answers never pass a capacity, and a
private club's events are only answered by its members. Each start is the host's wall clock turned
into UTC by Postgres, so they land on the hour locally.

The demo fan hosts the watch party (as its club's owner) and the midnight screening (as its page's
owner), is going to the cosplay day and the retro night (with reminders off), and is interested in
the karaoke night.

## The API for the app

All under `/api/v1`, with a token:

| Method and path | Returns |
|---|---|
| `GET /events?kind=&format=&after=` | Upcoming `EventCard`s, soonest first, and `next` |
| `GET /me/events` | The fan's answered events in the next 90 days, each with `remind` and `reminders` to schedule |
| `GET /me/event-hosts` | The clubs and pages the fan may host as: `{ value, name }` |
| `POST /events` | Puts an event up: `title`, `kind`, `format`, `starts`, `ends`, `time_zone`, place fields, `capacity`, `host`. Returns `{ event }` |
| `GET /events/{id}` | `{ event }`, with the place left out when it's kept for people going |
| `GET /events/{id}/going` | `{ data }`: the people going, for the host team and people going; 403 otherwise |
| `PUT /events/{id}` | Edits (host team): `{ event }` |
| `POST /events/{id}/cancellation` | Cancels (host team): `{ event }` |
| `PUT /events/{id}/rsvp` | `status` (`going` or `interested`) and `remind`: `{ rsvp, remind, going_count, interested_count, full }` |
| `DELETE /events/{id}/rsvp` | Takes the answer back: the same shape, with `rsvp: null` |

Times go in as the host's wall clock (`2026-12-20T21:00`) with `time_zone`, and come out as UTC
ISO 8601 (`starts_at`), plus the wall clock (`starts_local`) for an edit form.
