# The home feed: pulled, not pushed

A fan's home is their feed: everything from the fans they follow, everything about the series
they watch, and their own posts, newest first. This chapter explains why Koma builds that feed
from scratch on every read instead of keeping a copy of it for every fan, how one SQL statement
does it in a fraction of a millisecond, and how the spoiler shield gets stricter for posts that
come to you instead of posts you went looking for.

## 1. What goes in, and in what order

A post is in a fan's feed when it is live, its author is visible, and at least one of these is
true:

1. they wrote it;
2. they follow its author;
3. it is about a series on their watchlist whose status isn't `dropped` (planned, watching,
   paused and completed all count).

The order is newest first by post id. Ids rise with time (the seeder inserts oldest first for the
same reason), so "newest" needs no timestamp column and no tie-breaker. There is no ranking: with
no reactions yet, newest-first is the honest order. A post that gets in two ways (a fan you follow
writing about a show you watch) appears once.

| Case | In the feed? |
|---|---|
| A post by a fan I follow | Yes |
| A stranger's post about a series I'm watching | Yes |
| A stranger's post about a series I dropped | No |
| A followed fan's post about a series I dropped | Yes: follows win |
| My own post | Yes |
| Anyone's removed post, my own included | No (my own stays on my profile and its page, with the reason) |
| A banned author's post | No, for followers and watchers alike, until the ban is lifted |
| A suspended author's post | Yes: a suspension stops new posts, it doesn't hide old ones |
| A marked spoiler the shield covers for me | Yes, covered: no text, no pictures |
| An unmarked post about an episode I haven't reached, still recent | Yes, covered (section 6) |

The feed is built only from the reader's own lists, and every card is the same `PostCard` every
other screen sends, so it reveals nothing about anyone else's follows or watchlist.

## 2. Fan-out or pull

There are two classic ways to build a feed.

- **Fan-out on write** keeps a `feed_entries` table: when someone posts, a job writes one row into
  the feed of everyone who should see it. Reading is one index range scan.
- **Pull on read** keeps nothing: each read asks the posts table for the newest posts from the
  reader's sources and merges them.

Fan-out is the textbook answer for follows. Koma's feed has a second source, though, and it
changes the arithmetic. On a model of the full showcase (a million fans, half a million posts):

| | Rows a fan-out table would hold |
|---|--:|
| From follows | 12.4 million (25 a post; at most 83,075 for one post) |
| From watchlist series | **9.7 billion** (19,592 a post; at most 643,000 for one post) |

A series behaves like a celebrity account whose followers grow with the whole site: one post about
the best-watched series would write 643,000 rows. That rules out fan-out for series at any
threshold, so the read path has to pull series posts whatever else is decided, and once it pulls
those, pulling the follows too costs a tenth of a millisecond more.

Pull has a second advantage that matters more than speed: **there is nothing to keep in step.** A
stored feed has rows pointing at posts that have since been removed, at authors since banned or
blocked; every one of those is a leak until a cleanup job catches it. A pulled feed is always
exactly what the tables say right now (section 7).

**When to add a follow fan-out.** When either is true on production data, not before: the p95
number of fans followed passes about 500 (the follows part then costs more than the series part),
or the id statement's p95 passes 5 ms. The seam is `feed::ids`: it returns ids, and a feed table
would replace only its first branch.

## 3. One statement, three branches

[`src/actions/feed.rs`](../src/actions/feed.rs) holds the statement. `$1` is the reader, `$2` the
cursor (exclusive; `i64::MAX` for the first page), `$3` how many ids (21).

```sql
SELECT id FROM (
  SELECT p.id FROM (SELECT followee_id FROM follows WHERE follower_id = $1 LIMIT 2000) f
  CROSS JOIN LATERAL (
    SELECT id FROM posts
    WHERE user_id = f.followee_id AND removed_at IS NULL AND id < $2 AND <visible author>
    ORDER BY id DESC LIMIT $3) p
  UNION ALL
  SELECT p.id FROM (SELECT series_id FROM watchlist_entries
                    WHERE user_id = $1 AND status <> 'dropped'
                    ORDER BY updated_at DESC LIMIT 500) w
  CROSS JOIN LATERAL (
    SELECT id FROM posts
    WHERE series_id = w.series_id AND removed_at IS NULL AND id < $2 AND <visible author>
    ORDER BY id DESC LIMIT $3) p
  UNION ALL
  SELECT own.id FROM (SELECT id FROM posts
                      WHERE user_id = $1 AND removed_at IS NULL AND id < $2
                      ORDER BY id DESC LIMIT $3) own
) c GROUP BY id ORDER BY id DESC LIMIT $3
```

- **`LATERAL` with a `LIMIT` per source.** Each followed fan and each watched series is asked for
  its 21 newest posts older than the cursor, straight off an index in id order, and the 21 newest
  of all of those are the page. No source ever reads more than a page, however much it has
  posted.
- **Keyset, not offset.** Twenty posts are shown; the twentieth id is the next cursor; the
  twenty-first only says whether there is another page. Page 50 costs what page 1 does. This is
  what `posts::feed` already did for profiles, so `feed::page` is the id statement followed by
  `posts::feed(ids, Reader::Fan(Some(reader)), Cover::UnseenEpisodes)`.
- **No `OR`.** "Followed, or watched, or mine" written as one `WHERE` would defeat every index;
  three branches each read one index in order, and one statement text serves every reader and
  every page, so Postgres caches one plan (section 4).
- **`GROUP BY id`** removes the post that arrives two ways.
- **The caps** (2,000 follows, the 500 most recently updated watchlist entries) bound what one
  request can cost. Nobody in the seed is near them; they stop an account built to be expensive.
  Since a capped feed would silently ignore follows past 2,000, `follows::follow` refuses the
  2,001st with a plain message, so the cap is never reached by following.

`db::query!` wants a string literal, so the statement is a `const` built with `concat!` from a
`macro_rules!` fragment, and run through the connection's raw `query(&'static str)` with three
`bind`s.

## 4. Two indexes, and the plan they get

[`database/migrations/2026_12_10_090000_add_feed_indexes.rs`](../database/migrations/2026_12_10_090000_add_feed_indexes.rs)

```sql
CREATE INDEX posts_series_index ON posts (series_id, id DESC) INCLUDE (user_id)
    WHERE removed_at IS NULL AND series_id IS NOT NULL;
CREATE INDEX users_banned_index ON users (id) WHERE banned_at IS NOT NULL;
```

- The episode index can't serve "posts about this series, newest first": it orders by episode
  before id. `INCLUDE (user_id)` lets the visible-author check run from the index alone.
- `users_banned_index` holds only banned accounts, so "is this author banned?" is one probe of a
  one-page index.
- **Both predicates are parameter-free.** Chapter 09 told the story of a statement that Postgres
  re-planned on every call because its cached, generic plan couldn't prove a partial index's
  predicate. A predicate with no parameters and no casts is one a generic plan can always prove:
  the statement's own `removed_at IS NULL` matches the index's word for word.

The follows branch uses the existing `posts_author_index (user_id, id DESC) WHERE removed_at IS
NULL` and `follows_pkey`; the watchlist read uses `watchlist_entries (user_id, updated_at)`.

**Measured on the local database** (showcase profile with 2,000 fans: 49,871 follows, 40,641
watchlist entries, 931 posts; after `VACUUM (ANALYZE)`; warm; the statement `PREPARE`d, run six
times, then `EXPLAIN (ANALYZE, BUFFERS)`, under `plan_cache_mode = force_custom_plan` and
`force_generic_plan`):

| Reader | Follows | Series | Buffers | Custom: plan / run | Generic: plan / run |
|---|--:|--:|--:|--:|--:|
| A new fan with nothing | 0 | 0 | 6 | 0.375 / 0.045 ms | 0.005 / 0.029 ms |
| The demo fan | 19 | 8 | 120 | 0.346 / 0.105 ms | 0.009 / 0.105 ms |
| A typical fan (#93) | 24 | 19 | 149 | 0.27–0.46 / 0.13–0.15 ms | 0.006–0.011 / 0.11–0.20 ms |
| The busiest feed (#1406) | 50 | 39 | 271 | 0.338 / 0.175 ms | 0.007 / 0.22 ms |
| Typical, half-way down (`before` = median post) | 24 | 19 | 130 | | 0.116 ms |
| Busiest, half-way down | 50 | 39 | 226 | | 0.184 ms |

The timings come from a quiet run just before the seed gained the demo's four feed posts; the
buffer counts were measured again after, on the seed as committed (timings taken then, with other
builds loading the machine, were two to five times slower and say nothing about the statement).

Under the default `plan_cache_mode = auto`, Postgres switched to the generic plan after the fifth
run for every reader (planning 0.006–0.010 ms from then on). Both modes produce the same nodes:

```
Limit                                                                  Buffers: shared hit=149
  Group  Group Key: posts.id
    Merge Append  Sort Key: posts.id DESC
      Sort
        Nested Loop
          Limit -> Index Only Scan using follows_pkey (follower_id = $1)
          Limit -> Nested Loop Anti Join
                Index Only Scan using posts_author_index
                    Index Cond: ((user_id = follows.followee_id) AND (id < $2))   Heap Fetches: 0
                Index Only Scan using users_banned_index (id = posts.user_id)
      Sort
        Nested Loop
          Limit -> Sort -> Bitmap Heap Scan on watchlist_entries
                    Recheck Cond: (user_id = $1)  Filter: (status <> 'dropped')
                    -> Bitmap Index Scan on watchlist_entries_user_id_updated_at_index
          Limit -> Nested Loop Anti Join
                Index Only Scan using posts_series_index
                    Index Cond: ((series_id = watchlist_entries.series_id) AND (id < $2))
                Index Only Scan using users_banned_index (id = posts_1.user_id)
      Limit -> Index Only Scan using posts_author_index ((user_id = $1) AND (id < $2))
```

What to look for when you repeat this: both modes use `posts_series_index` and
`users_banned_index` (a fall-back to the episode index plus a sort, or a Seq Scan on `users`, means
a partial predicate wasn't proved); `Heap Fetches: 0` on the post indexes after a `VACUUM`; and
planning in microseconds from the sixth run. If planning stays near 0.3 ms, Postgres is
re-planning each time.

After the ids come `hydrate` (one joined statement) and the pictures statement, both cached plans
already: three statements for a page of the feed.

## 5. Who is left out, and why before the `LIMIT`

Removed posts and banned authors are left out **inside the id statement**, not afterwards:

```sql
NOT EXISTS (SELECT 1 FROM users b WHERE b.id = posts.user_id AND b.banned_at IS NOT NULL)
```

It is written once (`visible_author!()`) and spliced into each `LATERAL`, before its `LIMIT`. The
position is the whole point. Suppose it were applied after the merge, and a banned author had 25
newer posts about a series: they would fill that series' 21 slots, be thrown away, and the
cursor would move past everyone else's older posts about it. Those posts would never appear on
any page. Inside the `LATERAL`, the hidden author's rows are skipped while reading, and the slots
go to visible posts. `a_hidden_authors_newer_posts_never_hide_an_older_visible_one` pins this.

`hydrate` checks removal and bans again: the id statement keeps pages full, and `hydrate` is the
door every screen goes through.

**Blocks and mutes** (the safety track) go in the same fragment, as more `NOT EXISTS` probes on
`$1`; the marker `// track B: block filter goes here` sits there. Keep the `NOT EXISTS` shape: it
probes per row on the page, so it costs the same with ten blocks or ten thousand, where `NOT IN`
would grow with the list.

**Staff** reading their own home are `Reader::Fan(their id)`, never `Reader::Staff`: the home feed
shows nobody anything The Desk would.

## 6. The shield in a feed that comes to you

On an episode page, the whole discussion sits behind the page's own shield until you've watched
the episode (chapter 05), so only posts their authors marked as spoilers get covered inside it.
The home feed has no outer shield, and it shows posts you didn't go looking for. So in the home
feed **a post about an episode counts as a spoiler whether or not its author marked it**, and then
the one rule in `spoilers::is_covered` decides as always: you've watched that far, you've finished
the series, or the episode's spoiler window has passed.

In code, `hydrate`'s old `reveal: bool` became an enum, so the third case has a name:

```rust
pub enum Cover {
    Marked,          // profiles, episode pages, the post page: what the author marked
    UnseenEpisodes,  // the home feed: marked spoilers, and any episode the shield covers
    Revealed,        // ?show=1
}
```

On the design model, the stricter rule covered 14 more items in 12,286 (0.1%): most episodes aired
long ago and their windows have passed. Those 14 are exactly the dangerous ones: a fresh episode,
not watched, not marked. Your own posts are never covered for you.

A post covered this way has `spoiler: false, covered: true`, and its tape doesn't call it a
spoiler, since its author made no such claim: it says "About {title} episode {n}, which you
haven't watched". "Show anyway" goes to `/p/{id}?show=1` as before. Profiles keep the old rule
until a shield-strength setting exists.

## 7. Nothing to keep in step

Every event takes effect on the next read, because the feed is computed from the tables those
events change:

| Event | What happens to feeds |
|---|---|
| A post is published | In its followers' and watchers' feeds on their next request. No job |
| Follow | The fan's posts appear at once, older ones included: that is the backfill |
| Unfollow | Their posts are gone at once, unless a watched series still brings one in |
| Add a series to the watchlist | Its posts appear at once, shielded by the new entry's progress |
| Drop or remove a series | Its posts are gone at once, unless a followed fan wrote them |
| Mark an episode watched | Posts about it uncover on the next request |
| Staff remove a post | Out of both partial indexes in the same transaction as the removal and its audit entry |
| Staff restore a post | Back, in its original place |
| Author banned, or the ban lifted | Every post hidden, or back; nothing to walk |
| A feed "went wrong" | It can't drift: there is no stored copy to rebuild |

No queue jobs are dispatched, so no request can make the server write more than its own row.

## 8. Infinite scroll

Laravel for Rust's Inertia adapter has it built in. `inertia::scroll_with` marks a prop for
Inertia's `<InfiniteScroll>` component; it takes any `Serialize` value that implements
`ProvidesScrollMetadata`, so a keyset feed doesn't need the query builder's paginator
([`src/http/handlers/home.rs`](../src/http/handlers/home.rs)):

```rust
#[derive(Serialize)]
struct FeedPage {
    data: Vec<PostCard>,
    #[serde(skip)] before: Option<i64>,
    #[serde(skip)] next: Option<i64>,
}

impl ProvidesScrollMetadata for FeedPage {
    fn scroll_metadata(&self) -> ScrollMetadata {
        // The client asks for /home?before={next}.
        ScrollMetadata::cursors("before", None, self.next.map(|id| id.to_string()),
                                self.before.map(|id| id.to_string()))
    }
}
```

- **Lazy rails.** A scroll request asks for the `feed` prop alone, and Inertia evaluates closures
  only for the props it was asked for. So the 推し, Continue watching, Born today and People to
  follow are all `inertia::lazy`: a page of the feed never pays for them again. A test makes a
  scroll request and checks every rail is missing from the answer.
- **`preserveUrl`** keeps `?before=` out of the address bar: a feed position isn't worth
  bookmarking, and a reload that lands mid-feed has no way back up.
- **`manualAfter={5}`**: after five automatic pages the next one waits for a "Show older posts"
  button, so a keyboard or screen-reader user can reach whatever follows the feed, and the page
  doesn't grow without end.
- **An ARIA feed:** `role="feed"` on the list, `aria-busy` while a page loads, each card already an
  `<article>` with a label. The loading line is text with `role="status"`. Cards in the home feed
  don't animate in, so nothing moves with or without either reduced-motion switch.

**The page's shape.** An endless feed means nothing under it is ever reached, so the four
discovery rails (Featured, Popular, Airing now, Highest rated) left Home for Browse, which has had
them since chapter 11. On wide screens the feed is a 640 px column with a sticky aside (your 推し,
Continue watching as a short list, Born today, People to follow); on phones the 推し and Continue
watching ride above the feed in one sideways row. A one-line prompt to post sits at the top.

**Empty and short feeds.** A new account, or anyone who follows nobody and watches nothing, sees
"Your feed is quiet", a button to Browse and the people-to-follow list. When the feed runs out:
"That's everything from the fans you follow and the series you watch."

## 9. The API and the app

| Request | Answers |
|---|---|
| `GET /api/v1/feed?before={id}` | `{ posts: PostCard[], next: id \| null }`, the same JSON as a fan's posts |
| `GET /api/v1/feed/new?since={id}` | `{ count, more, newest }`: how many feed posts are newer than the app's top post, at most 20 |

Both read the token's owner and nothing else: no parameter can name another fan, which is the
IDOR defence, and tests try `?user=`, `?viewer=`, `?handle=` and `?user_id=`. `/feed/new` is the
cheap "anything new?" call a native app makes when it comes to the front: the same cached id
statement, no text, no hydrating. Without `since`, every post counts, so an empty screen learns
that something arrived. Both sit behind the API's per-fan limit of 120 a minute.

The app's screens are being rebuilt as native SuperNative views in their own track; they read
these two endpoints.

## 10. The Desk's Feed panel

Staff get questions like "my feed is empty" and "my home is slow". The person page,
`/desk/people/{user}`, has a Feed panel that answers both without showing a single post: how many
fans this person follows (and whether the 2,000 cap applies), how many series feed it (and how many
are dropped), how many posts reached the feed this week, when the newest arrived, and how long the
id statement took for them, run once as that person. It is a deferred prop, so the page draws first,
and it sits under `DeskPolicy::view_people` like the rest of the page.

There is no "view as": reading someone's feed means reading their follows, their watchlist and the
spoilers it covers for them, and none of that is needed to answer either question.

## 11. Limits

- **2,000 follows** per account, enforced in `follows::follow`.
- **The 500 most recently updated watchlist entries** feed the feed.
- **120 reads of `/home` a minute** per fan (`throttles::feed()`). `/home` was unlimited, and the
  feed made it the most expensive signed-in read. Scrolling a page every half second for a minute is
  a fast reader; a script walking a feed in a loop is not. `KOMA_READS_PER_MINUTE` raises it for
  benchmark servers, where one load-testing client is one fan.
- A cursor that isn't a number is ignored (first page); zero or less is an empty page.

## 12. Not here yet

- **A "new posts" pill on the website**, live: the realtime track adds it where
  `// track D: realtime "new posts" pill goes here` sits in `home::show`.
- **Ranking:** needs reactions, and an honest reason to leave newest-first.
- **"Because you watch …" on a card:** cheap (the statement knows which branch a post came from),
  but it changes `PostCard`, which five screens share.
- **Follow fan-out for small accounts,** when the rule in section 2 trips: a `feed_entries` table
  replacing the first branch, filled by an idempotent job keyed by post id, with `hydrate` still the
  door so a stale row can never show a removed post.
- **Blocks and mutes**, from the safety track, in `visible_author!()`.
- **A shield-strength setting** that lets a fan choose the stricter rule everywhere.

## 13. How fast, tests, try it

**Pages, signed in** (release build, `benchmarks/run.sh --only home,home_older,home_busy`; the
runner signs in with `curl` and hands the session cookie to `oha`; results in
[`benchmarks/results/`](../benchmarks/results/)):

| Scenario | Request | req/s | p50 | p95 | p99 |
|---|---|--:|--:|--:|--:|
| home | `GET /home` as the demo fan | 2,127 | 1.9 ms | 149 ms | 423 ms |
| home_older | `GET /home?before={median post}`, the `feed` prop only | 3,748 | 0.77 ms | 59 ms | 334 ms |
| home_busy | `GET /home` as the busiest feed | 2,371 | 1.8 ms | 133 ms | 408 ms |

Read these with care: the load average was 15 at the start and 55 by the end, with other copies of
Koma compiling on the same laptop, and one of the nine runs collapsed to 400 requests a second. The
medians (under 2 ms) are what one request costs; the tails are what waiting for a CPU costs. They
fail the budgets in `budgets.json` (p95 60 ms, 40 ms for `home_older`), and the run will be repeated
on a quiet machine before the track merges. For comparison, other signed-out pages measured earlier
today at a load of 6 had p95s of 3 to 7 ms.

**Update, same day, on a quiet machine (load 2):** `home_busy` again had a long tail (905 requests
a second, p50 2.9 ms, p95 242 ms), so the load wasn't the cause. The cause is the rate limiter:
`/home` is throttled, the counter lives in the `database` cache store, and fifty connections
signed in as one fan all update that fan's one counter row. With `CACHE_STORE=memory` the same run
gives 3,227 requests a second, p50 15 ms, p95 19 ms, inside the budget. Chapter 14, section 10,
explains it and why production wants Redis for the cache.

**Tests.** [`tests/feed.rs`](../tests/feed.rs) covers each way in and each way out (removed, banned,
dropped, unfollowed), a post that arrives twice, a hidden author's newer posts never hiding an older
visible one, 45 posts paging as 20, 20 and 5, odd cursors, both shield rules, the statement having
no `OR` and the visible-author check in every branch, a scroll request skipping every rail, guests,
fans mid-onboarding and suspended fans kept out, no parameter reaching another fan's feed, the read
limit, the follow limit, both API endpoints, and the Desk panel's counts (and that it shows no post
text, and that fans and the catalogue role can't open it). [`tests/seeding.rs`](../tests/seeding.rs)
seeds twice and checks the demo fan's first page is the same and shows every rule.

**Try it.** Sign in as `demo@koma.test` (password `password`) and open `/home`. The seed puts four
posts from the fans the demo follows at the top: an open post about the latest episode they've seen,
a marked spoiler and an unmarked post about the next episode, and a post about the series they
dropped, shown because they follow its author. With the invented catalogue (`koma:seed --invented`),
the next episode is Starfall Academy's and still inside its spoiler window, so the middle two arrive
covered, each with its own tape. With the real catalogue every episode on the demo's list aired
years ago, the window has passed, and all four are open: the shield expires, as chapter 05 says.
