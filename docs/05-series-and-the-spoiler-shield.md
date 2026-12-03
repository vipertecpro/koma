# Series, the watchlist and the spoiler shield

Milestone 2 gives Koma something to talk about: a catalogue of anime series with their episodes
(real ones from open data, see [chapter 06](06-real-catalogue-and-characters.md), or invented ones), a watchlist on every fan's profile, and the **spoiler shield**, the one rule that decides
whether something about an episode stays covered for you. Posts
([chapter 09](09-posts.md)) reuse the same rule, so it's built and tested on its own first.

## The tables

| Table | Key | What it holds |
|---|---|---|
| `series` | `id`, unique `slug` | title, native title, format, status, season, studio, genres (`jsonb`), `episodes_count`, `watchers_count`, `spoiler_window_days` |
| `episodes` | `id`, unique `(series_id, number)` | title, `aired_at` (empty until it airs), length |
| `watchlist_entries` | `(user_id, series_id)` | status, episodes watched, score from 1 to 10 |

The watchlist has no `id` column. A fan has at most one entry per series, so the pair *is* the
key, and the primary key index answers both "is it on my list?" and "what's on my list?" without a
second index. `CHECK` constraints keep the status to the five allowed values, the score between 1
and 10 and progress at zero or more, so even a bug can't write nonsense
([migration](../database/migrations/2026_12_02_173125_create_watchlist_entries_table.rs)).

`/series/{series:slug}` binds the series by its slug, the same way profiles bind by handle, so an
unknown slug is a 404 before any handler code runs.

## Counters that stay exact

A series page shows how many fans have it on their watchlist. Counting a million rows on every page
view would be slow, so `series.watchers_count` holds the number, and
[`actions/watchlist.rs`](../src/actions/watchlist.rs) changes it in the same transaction as the entry.
The interesting part is knowing whether an upsert inserted a row or updated one:

```sql
INSERT INTO watchlist_entries (...) VALUES (...)
ON CONFLICT (user_id, series_id) DO UPDATE SET status = EXCLUDED.status, ...
RETURNING (xmax = 0) AS inserted
```

`xmax` is a Postgres system column. A freshly inserted row version has `xmax = 0`; a row that the
`DO UPDATE` branch rewrote doesn't. One round trip tells us whether to add one to the counter, and
saving the same entry twice never counts the fan twice. Removing works the same way: the counter
only drops when the `DELETE` actually removed a row.

Progress is clamped to the episodes that exist, and reaching the last episode of a finished series
marks it completed. "I've watched it" never moves progress backwards, so marking episode 2 after
episode 5 keeps you at 5.

## The spoiler shield

[`actions/spoilers.rs`](../src/actions/spoilers.rs) holds the whole rule as one pure function:

```rust
pub fn is_covered(progress: Option<Progress>, episode: i32, aired_at: Option<Timestamp>,
                  window_days: i32, now: Timestamp) -> bool
```

Something about an episode is **uncovered** when you've watched that far, you've finished the
series, or the episode aired longer ago than the series' spoiler window (30 days by default,
chosen per series in The Desk). Everything else stays covered, including episodes that haven't aired.

Because it takes plain values and no database, the rule is tested directly in
[`tests/spoilers.rs`](../tests/spoilers.rs), boundaries included, and the HTTP tests in
[`tests/series.rs`](../tests/series.rs) check that the episode page and the API use it. The page
draws the covered state with the `SpoilerShield` component from `@koma/ui`: screentone with a
strip of warning tape, which lifts when you tap it or mark the episode watched.

The home feed applies the rule more strictly: there, a post about an episode counts as a spoiler
even when its author didn't mark it, because it came to you unasked ([chapter 12](12-home-feed.md#6-the-shield-in-a-feed-that-comes-to-you)).

The mobile API returns the covered episode numbers with each series
(`GET /api/v1/series/{slug}` → `"covered": [3, 4]`), so the app never has to copy the rule.

## Finding a series fast

The catalogue page filters by title, genre and status, most-watched first. Each filter has an index
that fits it:

- **Title**: a trigram index on `lower(title)` (`pg_trgm`), so `LIKE '%lamp%'` uses the index
  instead of reading every row.
- **Genre**: a GIN index on the `genres` `jsonb` column, used by `genres @> '["Mecha"]'`.
- **Order**: `(watchers_count DESC, id)`, so the first page reads 25 index entries.

All three filters live in one query with bound parameters. An empty filter switches itself off
(`{q} = '' OR ...`), so there's no SQL built from strings. [Chapter 11](11-browse.md) replaces this
with a statement per list, which plans better, and adds the Browse lists.

## Covers without image files

When a series has no key art (an invented series, artwork switched off, or an image that fails to
load), [`Poster`](../packages/ui/src/components/SeriesCover.tsx) draws one from the series' id: a
dusk gradient in one of eight hues, one of six quiet compositions (a low sun, ripples, light bands,
a crescent moon, ridges, a halftone sphere), the native title set vertically in mincho, and the
title along the foot. The same id always draws the same poster, nothing is stored, and the art is
original. It uses inline styles rather than Tailwind classes, so the mobile app draws the same
posters.

## The catalogue in The Desk

Catalogue editors (the `catalogue.edit` permission, held by the owner, admin and catalogue roles)
add series at `/desk/catalogue`, edit them, and append episodes. Episode numbers are always the
next one in line, so episode pages and watchlist progress can't drift apart. Every change is
written to the audit log. A moderator without the permission gets a 403, and someone without
Desk access gets the usual 404.

## Seeding the catalogue

`koma:seed` builds the catalogue after the fans: 300 series in the dev profile and 3,000 in the
showcase profile, each generated purely from its id, so the watchlist generator knows a series'
episode count without asking the database. Fans pick about 20 series each, skewed toward popular
ones the same way follows are, with realistic statuses, progress and scores.

To refresh only the catalogue and keep a million fans you've already seeded:

```bash
scripts/db.sh koma:seed --profile showcase --catalogue-only
```

On the showcase profile, the 20,021,894 watchlist entries go in at about 507,000 rows a second
(39.5 s). Rebuilding their primary key, two indexes and two foreign keys afterwards takes 52 s. The
whole showcase seed, with a million fans and 25 million follows, takes about four and a half
minutes; [chapter 02](02-database-roles-and-seeding.md#load-first-index-after) shows each step.

The generator also keeps the demo data readable:

- Titles pair a first word with a second (*Starfall* + *Academy*). Neighbouring ids change both
  words, so the most popular series don't all start the same way.
- After the 576 originals, every pair gets a sequel or spin-off (*II*, *Zero*, *: Encore*,
  *: Gaiden*, *Next*). The suffix rotates by pair, so the Desk's "newest" list doesn't read
  *Next, Next, Next*.
- Episode titles come from 30 phrases with a stride of 7. Because 7 and 30 share no factor, no
  series repeats a title in its first 30 episodes.
- The demo account's watchlist is written by hand. *Starfall Academy* is at episode 18 of 24, so
  episodes 19 to 21 are always covered when you log in, and every status is on show.

## Try it

```bash
scripts/db.sh migrate && scripts/db.sh koma:seed
```

Open <https://koma.test/series>, add *Starfall Academy* to your watchlist, then open an episode
you haven't marked: its discussion is covered. Mark it watched and the shield lifts. Log in as
`catalogue@koma.test` (password `password`) to add a series of your own in The Desk.
