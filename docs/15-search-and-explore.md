# Search, explore and previews

Koma's search finds a series by any of its titles (English, romaji or Japanese), forgives a slip
of the finger, and also finds characters, fans and hashtags. `/explore` shows what fans are
talking about this week. Series and character links open a small preview card when you rest on
them. This chapter is about doing all of that with PostgreSQL alone: which indexes, which
operators, and the traps a cached plan sets.

Code: `src/actions/search.rs`, `src/actions/explore.rs`, `src/actions/previews.rs`, the handlers of
the same names, `resources/js/pages/Search.tsx`, `Explore.tsx`, `components/QuickSearch.tsx` and
`components/PreviewLink.tsx`. Migration: `2026_12_10_120000_add_search_indexes.rs`. Tests:
`tests/search.rs`.

## 1. What a fan sees

- **The header box** (wide screens) lists a few series, characters, fans and tags as you type,
  with "See all results" last. Arrow keys move, Enter opens, Escape closes the list (a second
  Escape clears the box). Enter with nothing picked opens the full search.
- **`/search?q=`** shows the same four groups, a few of each, with "See all" links. A tab (Series,
  Characters, Fans, Tags) shows twenty of one kind a page, up to ten pages.
- **`/explore`** has a big search box, this week's trending tags, the series the most different
  fans posted about, and the characters most often chosen as 推し. On phones the header's search
  icon goes here, so search is one tap away without a second box in a crowded header.
- **Preview cards** open over a post's series chip, character rows in search, and a profile's 推し
  card: poster or portrait, genres and tags, airing status, and, when you're signed in, your own
  watchlist status or "Your 推し".

## 2. Matching: three ways in, one ranking

A query goes through `normalize`: whitespace collapsed, lowercased, cut to 100 characters, and
refused under 2 characters (one letter matches half the catalogue and no index helps). Then each
row is a match if **any** of these hold:

| Test | Operator | Finds | Index |
|---|---|---|---|
| Substring | `text LIKE '%q%'` | "spirit" in "Spirited Away", "門" in "竈門炭治郎" | trigram GIN |
| Typo | `q <% text` (word similarity) | "narto" → "Naruto", "chihro" → "Chihiro" | the same trigram GIN |
| Words | `words @@ websearch_to_tsquery('english', q)` | "bathhouse spirits" in a synopsis, plurals and stems | full-text GIN |

and the matches are ordered **exact title → title starts with q → contains q → fuzzy**, then by
`word_similarity` (closest first), then by popularity (`watchers_count` for series, `oshi_count`
for characters), then `id` so pages never shuffle.

Why three? Trigrams are great at substrings and typos in any script, but know nothing about
words; full text knows that "spirits" and "spirit" are one word but can't match half a word or a
typo. Each covers the other's blind spot, and a `BitmapOr` of two index scans is cheap.

### The typo threshold

`<%` is true when `word_similarity(q, text)` is at least `pg_trgm.word_similarity_threshold`,
0.6 by default. Measured on our titles, one slip in a short word scores lower than that:
"narto" 0.50, "spirted" 0.55, "chihro" 0.57. At 0.45 those are found, and the ranking above
still puts real substring matches first. The setting is per session, so `search::run` opens a
transaction and calls `set_config('pg_trgm.word_similarity_threshold', '0.45', true)`: the
`true` makes it local to that transaction, so a pooled connection goes back unchanged. Every
query in the closure passed to `db::transaction` runs on that same connection, which is what
makes this work.

### Expression indexes, not generated columns

The indexes are on expressions:

```sql
CREATE INDEX series_search_text_index ON series USING gin
  (lower(title || ' ' || coalesce(title_romaji, '') || ' ' || coalesce(title_native, '')) gin_trgm_ops);
CREATE INDEX series_search_words_index ON series USING gin
  ((setweight(to_tsvector('english', title), 'A')
    || setweight(to_tsvector('simple', coalesce(title_romaji, '')), 'A')
    || setweight(to_tsvector('english', coalesce(synopsis, '')), 'C')));
CREATE INDEX characters_search_text_index ON characters USING gin
  (lower(name || ' ' || coalesce(name_native, '')) gin_trgm_ops);
CREATE INDEX hashtags_name_trgm_index ON hashtags USING gin (name gin_trgm_ops);
```

A generated column would be tidier to query, but it adds a column every `COPY` in the importer
and seeder must skip, and every write pays for it. An expression index costs nothing until it's
used. The price is that **the query must repeat the expression exactly**, or the planner won't
match it to the index. `search.rs` keeps each expression in one `macro_rules!` and builds the SQL
with `concat!`, so the query and the migration can't drift without the plan test failing.

Romaji goes through the `simple` dictionary, not `english`: "Sen to Chihiro no Kamikakushi"
isn't English, and English stemming would mangle it. Japanese titles rely on trigrams only
(Postgres has no Japanese parser); the database's `en_US.UTF-8` collation splits them into
characters, which is what makes `LIKE '%門%'` fast.

Fans use the existing `users_name_trgm_index` (`lower(name)`) and `users_handle_trgm_index`;
a leading `@` or full-width `＠` is dropped. Under three characters, fans and tags match by **prefix only**: `%ab%`
has no whole trigram inside a word, so the index would hand back every row of a table that grows
with sign-ups, while `ab%` it can serve. Series and characters keep substring matching at two
characters (two kanji are a real query, and the catalogue doesn't grow with traffic). Tags use `hashtags_name_trgm_index`; a leading `#`
or `＃` is dropped.

### Why not `#[model(searchable)]`

The framework's searchable models with the database engine run a `LIKE` or a full-text match per
field. That's no typo tolerance, no ranking by closeness, and no way to say "title before
synopsis". Search is the feature here, so it gets its own SQL. A search server (Meilisearch) is a
later owner decision; the API wouldn't change.

## 3. Plans a cached statement can use

docs/11 explains the trap: after five runs, Postgres may switch a prepared statement to a
**generic plan**, made without knowing the parameters. A condition like
`($kind = 'series' AND ...)` that only an actual value makes cheap becomes a sequential scan.
So each kind is its own statement with no optional branches, and the test
`each_search_statement_can_use_its_index_in_a_generic_plan` proves it the same way the feed does:

```sql
PREPARE series_search(text, text, text, bigint, bigint) AS <SERIES>;
SET LOCAL plan_cache_mode = force_generic_plan;
EXPLAIN EXECUTE series_search('naruto', '%naruto%', 'naruto%', 7, 0);
```

and asserts the plan names `series_search_text_index` and `series_search_words_index`.
(`EXPLAIN (GENERIC_PLAN)` would be shorter, but it can't go through sqlx's extended protocol with
zero parameters bound.)

Paging is `OFFSET`, which is normally the wrong tool. Here results are ranked by relevance, not
by a column a keyset can follow, and the depth is capped at ten pages of twenty; the most
`OFFSET` ever skips is 180 rows of an already-filtered set.

## 4. Explore

`/explore` is the same for everyone, so it's computed at most once every five minutes and kept in
the cache under `explore:v1` (`cache::remember`). Three queries:

- **Trending tags**: uses in `post_hashtags` from the last 7 days, counting only visible posts by
  fans who aren't banned, never hidden tags; top 12.
- **Talked about**: series ranked by **distinct fans** posting this week, then posts, so one busy
  fan can't carry a series; top 8.
- **Most loved**: characters by `oshi_count`; top 8.

When a moderator hides or unhides a tag in Desk, `explore::forget()` drops the cached page after
the transaction commits, so a hidden tag disappears at once rather than within five minutes
(tested). A removed post or banned fan drops out at the next refresh; that delay is accepted.

## 5. Preview cards

`GET /previews/series/{slug}` and `/previews/characters/{slug}` answer small JSON: the card the
grid already uses, up to four catalogue tags (series), the most-watched series, birthday and
推し count (characters), and the viewer's own watchlist status or 推し, nothing about anyone else.
They're public like the pages they preview; signed out, the personal fields are `null`/`false`.

The component (`PreviewLink`) is a normal link that also:

- **Mouse**: opens after resting 450 ms; stays while the pointer is on the link or the card
  (WCAG 1.4.13 "hoverable"), closes 180 ms after it leaves both.
- **Keyboard**: opens when focus rests on the link (`:focus-visible` only, so a click doesn't
  open it), closes on blur.
- **Touch**: hold for 500 ms. Letting go then doesn't follow the link and the long-press menu is
  suppressed; a tap anywhere else closes it.
- **Escape** closes it from anywhere ("dismissible").
- It's `role="tooltip"`, the link points at it with `aria-describedby`, and it holds no links of
  its own, so there's nothing to tab into.
- It's placed with `position: fixed` below the link, above when there's no room, and clamped to
  the viewport.
- The fade-in is turned off under `prefers-reduced-motion` **and** Koma's own Reduce motion switch
  (`:root[data-reduced-motion]`).
- Each URL is fetched once per page load; a failed or rate-limited fetch is forgotten, so a later
  hover tries again. Artwork is hotlinked with `referrerPolicy="no-referrer"`.

## 6. The quick-search box

ARIA 1.2 combobox: focus stays in the input, `aria-activedescendant` names the highlighted option,
options sit in a `listbox` in one `group` per kind, and a polite live region says how many matches
there are. Requests are debounced by 200 ms, a new keystroke aborts the request in flight
(`AbortController`) so a slow answer can't overwrite a newer one, and answers are remembered per
query for the life of the page, so backspacing doesn't ask again. A 429 says "Try again in a
moment" instead of failing silently.

## 7. Privacy and who sees what

- **Fans**: only name, handle, avatar, verified and follower count; never email or anything from
  settings (a test searches for a fan's email and finds nothing). Banned fans and fans who never
  finished onboarding are left out. Suspended fans are still findable; suspension is temporary
  and their profile still exists.
- **Tags**: hidden tags never appear; neither do tags no post uses any more, nor tags whose
  only visible posts are by banned fans (an `EXISTS` on a live post by a fan in good standing).
- **Posts aren't searched.** Searching posts means applying every visibility rule (removed posts,
  banned authors, the spoiler shield, and blocks later) to free text, and ranking them; it's a
  bigger feature and an owner decision below. The tag pages already cover "posts about X".
- **Saved posts** never appear anywhere here.

## 8. Edge cases (rulebook §3)

| Ask | Answer here |
|---|---|
| Nothing there yet? | An empty query explains what you can search for and links to Explore; no matches suggests another spelling or the Japanese title and links to Browse; a quiet week on Explore says so and links to Browse |
| Signed out, suspended, banned? | Website search, explore and previews are public, like the catalogue; previews leave out personal fields. The API needs a token from a fan in good standing; a suspended fan's token gets 401 (tested) |
| One letter, 5,000 letters, `%`, `_`, `\`? | Under 2 characters returns empty groups without touching the database; over 100 characters is cut; a `q` over 200 falls back to empty (the query struct is lenient, so nothing answers 422). `%`, `_` and `\` are escaped, so they match themselves |
| Unknown `kind`, page `zero` or 99? | An unknown kind is "all"; an unreadable page is 1; past page 10 is clamped to 10 (tested). "All" is always page 1 |
| CJK, full-width, right-to-left? | Trigrams work on any script; `＠` and `＃` count like `@` and `#`; titles and names wrap; the query is shown in the heading as typed |
| Two requests at once? | Reads only; the quick box aborts stale requests so answers can't arrive out of order |
| Rate limited? | `search` 120 a minute per fan or address (the quick box costs one per pause, not per key), `previews` 120 a minute; the box and cards say so or stay quiet, and retry later |
| A hidden tag, removed post, banned fan? | A hidden tag leaves search at once and Explore at once (cache forgotten); removed posts and banned fans leave Explore within five minutes |
| Old app, new API? | New routes only; group shapes are stable `{items, more}` |
| Reduced motion, keyboard, screen readers? | The card's fade honours both switches; the box is a full combobox; cards are tooltips read as the link's description; tabs and pages are links with `aria-current` |
| Someone else's data? | Previews only ever read the viewer's own watchlist and 推し; fan results carry no private fields (tested) |

## 9. For the app (`/api/v1`, token auth)

| Method | Path | Returns |
|---|---|---|
| GET | `/search?q=&kind=&page=` | `{q, kind, page, series, characters, fans, tags}`; each group is `{items, more}`; "all" has 6/6/4/8, a kind 20 a page |
| GET | `/search/quick?q=` | The same shape with 5/3/3/3: the cheap as-you-type call |
| GET | `/explore` | `{trending: [{name, posts}], active: [{series, posts, fans}], loved: [{character, fans}]}`, cached 5 minutes |
| GET | `/series/{slug}/preview` | `{series, tags, watchlist}` |
| GET | `/characters/{slug}/preview` | `{character, series: {slug, title}, birthday: [month, day], fans, mine}` |

## 10. Seeds and speed

The search tests make their own small catalogue (a title in three scripts, a contains-only title
to check ranking, characters, fans with and without onboarding, a banned fan, hidden and visible
tags). The dev and showcase seeds already give search 3,000 series, 5,000 characters and 2,000
fans to work on; nothing was added to them.

`benchmarks/run.sh --only search,search_kind,quick,quick_typo,explore,preview` (oha, 50
connections, median of three 10-second runs, release build, this machine). The query is a word of
the most-watched title ("spirited"); `quick_typo` drops its second letter, which only the trigram
path finds.

| Scenario | Default cache (database) | Memory cache | Budget p95 |
|---|---|---|---|
| `search` (all four groups) | 1,689 req/s, p50 4.0 ms, p95 174 ms | 2,589 req/s, p95 25.6 ms | 60 ms |
| `search_kind` (series, 20) | 1,598 req/s, p95 193 ms | 2,473 req/s, p95 29.2 ms | 60 ms |
| `quick` | 1,703 req/s, p95 171 ms | 2,173 req/s, p95 34.5 ms | 40 ms |
| `quick_typo` | 2,658 req/s, p95 99.7 ms | 5,941 req/s, p95 11.2 ms | 40 ms |
| `explore` (cached page) | 17,446 req/s, p95 3.8 ms | not throttled | 40 ms |
| `preview` | 2,329 req/s, p50 0.9 ms, p95 123 ms | 15,023 req/s, p95 4.2 ms | 25 ms |

The left column has the same shape docs/14 found: a tiny median and a long tail on every
throttled route, and none on `explore`, which isn't throttled. A preview is two indexed reads,
yet its p95 was 123 ms. The tail is the rate limiter: with `CACHE_STORE=database` one load-testing
fan updates one counter row per request, and those updates queue on the row lock. Rerun with
`CACHE_STORE=memory` (set in the shell; the process environment wins over `.env`), every
scenario is inside its budget; those are the numbers the budgets are checked against. Results:
`benchmarks/results/2026-12-03-search+search_kind+quick+quick_typo+explore+preview/` and
`2026-12-03-search-routes-memory-cache/`. Real traffic spreads over many fans and rows, so this
is a load-test artefact, but it's one more reason for the Redis decision below.

A query that matches many synopses (`spirited`) costs more than a typo that matches two titles:
the full-text recheck computes `to_tsvector` on each candidate's synopsis. If search grows slow,
a stored `tsvector` column is the next step.

## 11. Waiting on other tracks and the owner

**Markers**

- Track B (blocking): `search::fans` leaves a `track B:` comment where fans the searcher blocked,
  and fans who blocked the searcher, should be left out. `run` will need the viewer passed in for
  that. Previews and Explore show no fans, so nothing else changes.
- Track D (realtime): nothing; Explore refreshes on its five-minute cache and the box asks as you
  type.

**Owner decisions (with the default used until decided)**

- **Searching posts**: not built. Default: search series, characters, fans and tags; tag pages
  stand in for "posts about X".
- **Voice actors and staff**: not searched (the catalogue has them only as credits). Default: no.
- **A search server (Meilisearch)**: not needed at this size. Default: Postgres until search p95
  passes its budget on real traffic.
- **Redis for the cache in production** (also docs/14): Explore's cached page and the rate
  limiter's counters both live in the cache; with `CACHE_STORE=database` every throttled request
  writes a row. Default: database until Redis is decided.
