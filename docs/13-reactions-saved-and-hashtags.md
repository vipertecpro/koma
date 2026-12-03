# Reactions, saved posts and hashtags

Three small features that let fans answer a post without writing one: a reaction from a fixed six,
a private list of posts to come back to, and hashtags that gather posts about the same thing. This
chapter explains how each count stays exact when two taps land at once, why a saved list is keyed
by the save and not the post, and how a hashtag is read the same way on the server and in the
browser.

## 1. Reactions: one per fan, six kinds

Koma's reactions are sound effects anime fans already use: ドキドキ (doki), 尊い (toutoi),
ワクワク (waku), ｗｗｗ (www), ぐすん (gusun) and ゴゴゴ (gogogo). The kana is what people see;
the meaning ("Love it", "Precious", …) is the accessible name and the hover hint. The set lives
in three places that must agree: `REACTIONS` in `@koma/ui`, `reactions::KINDS` in Rust, and a
`CHECK` on the tables.

A fan holds **at most one reaction** per post or comment: `(post_id, user_id)` is the primary key
of `post_reactions` (and `comment_reactions` for comments). Choosing another kind replaces the
first; choosing the same one again changes nothing.

### Counting without drift

The counts a card shows live in their own small tables, `post_reaction_counts (post_id, kind,
count)`, rather than in `posts`. Two reasons:

- A popular post is busy. Comments already lock the post's row while they change
  `comments_count` (chapter 10). Keeping reaction counts elsewhere means a burst of reactions
  never waits behind a comment, and the other way round.
- Updating a narrow row is cheap. A `posts` row carries the post's text; changing a counter
  there writes a new version of all of it.

The write is one transaction, and its first statement settles every race on its own:

```sql
INSERT INTO post_reactions (post_id, user_id, kind, created_at) VALUES ($1, $2, $3, now())
ON CONFLICT (post_id, user_id) DO UPDATE SET kind = EXCLUDED.kind, created_at = now()
WHERE post_reactions.kind <> EXCLUDED.kind
RETURNING old.kind AS was
```

`RETURNING old.kind` is new in PostgreSQL 18: it reports the row as it was before the statement
changed it. So the statement answers three ways:

| Result | What happened | Counts |
|---|---|---|
| a row, `was` is `NULL` | a new reaction | +1 for the new kind |
| a row, `was` is a kind | the fan changed their mind | −1 for the old kind, +1 for the new |
| no row | the same kind again (a double tap) | nothing |

Two requests from the same fan at the same moment (a double tap, or a phone and a laptop) queue
on the reaction row's lock. The second sees the first's committed row and answers from that. No
read-then-write happens in Rust, so nothing can count twice.

The count changes then run **in kind order**. Two fans swapping on the same post (one from
ドキドキ to 尊い, the other back) would otherwise lock the two count rows in opposite orders and
deadlock. Sorted, they always queue the same way. Taking a reaction back is
`DELETE … RETURNING kind`, then −1. A second delete finds nothing and changes nothing.

`koma:recount` rebuilds the counts from the reactions with a full join, so a kind whose reactions
are all gone drops back to zero. The tests run it after every sequence and expect "0 corrected".

### What a card carries

`PostCard` and `CommentCard` gained three fields; API v1 only grows (rulebook §1):

- `reactions`: `[{kind, count}]`, most used first, kinds with no reactions left out;
- `my_reaction`: this reader's own kind, or `null`;
- `saved` (posts only): whether this reader saved it.

The reader's own reaction and save come from two scalar subqueries inside `hydrate`'s main
statement. The counts come from one extra statement over the whole page,
`post_id = ANY(string_to_array($1, ','))`, with one array parameter so one cached plan serves
every page (chapter 11). Staff reading through The Desk get `null` and `false`: the Desk shows
posts, not anyone's choices.

### On the website

The reaction bar shows the kinds people chose, each a toggle, plus a ＋ that opens all six. A tap
shows its result at once (a guess, worked out from the current counts). The JSON reply replaces
the guess with the server's exact counts. If the write fails, the bar goes back to how it was and
says why. A 429 says how many seconds to wait, from `Retry-After`.

The request goes through Inertia's own HTTP client (`resources/js/lib/send.ts`), not a page
visit. A visit would reload `/home` and throw away an infinite feed the fan has scrolled five
pages into. The client carries the XSRF token like any Inertia request.

The website's routes (`POST /p/{post}/reaction` and friends) call **the same handlers** as the
app's (`POST /api/v1/posts/{post}/reaction`). Only the guard differs, so both doors share one rule
and one policy.

The picker opens with focus on its first choice. Escape closes it and returns focus to the ＋.
Its fade-in is a CSS transition that the global reduced-motion rule in `@koma/ui` switches off
for both the system setting and Koma's own. The "pop" when you press a reaction is
`motion.pop`, which checks both too.

### Who can react

Only to what the fan can see: `posts::open` is the post page's own rule (author not banned) plus
"not removed by staff". A comment must be readable in its thread: `comments::open_thread`, so a
reply under a removed first comment is out of reach too. Anything else is a 404, never a 403, so
the answer doesn't confirm a removed post exists. Guests are sent to sign in. Suspended fans are
signed out by the session middleware, and their tokens stop working.

## 2. Saved posts

`saved_posts (id, user_id, post_id)` with `UNIQUE (user_id, post_id)`: saving twice is
`ON CONFLICT DO NOTHING`, and unsaving is a delete.

The list is **newest saved first**, so it pages by the save's own `id`, not the post's. An old
post saved today comes first, and the cursor is `saved_posts.id`. The index is
`(user_id, id DESC)`. As in the home feed, posts since removed and authors since banned are
filtered before the `LIMIT`, so a run of them never leaves a page short. The save row stays, so a
post restored by staff comes back to the list on its own.

Privacy is structural rather than checked:

- `/saved` and `GET /api/v1/saved` take no fan in the address, so there is no other fan's list to
  ask for.
- `saved` on a card is computed for the reader alone.
- No Desk page lists saves.

Unsaving works even for a post that has since been removed, so a fan can always tidy their own
list.

## 3. Hashtags

### Reading a tag

A tag is `#` or `＃` (the full-width form Japanese keyboards type) followed by letters, digits and
`_`, with at least one letter. It is stored lowercase. The rule comes from how people already
write tags elsewhere:

- The `#` must start the text or follow something that isn't part of a word. So `C#`, `&#39;`
  and `今日の#tag` aren't tags. Japanese writers put a space or a bracket before a tag:
  `「#推しの子」` is one.
- Nothing inside a web address is a tag (`https://example.com/#/route`). An address ends where
  the website's link finder ends it, before trailing punctuation.
- More than 50 characters isn't a tag at all, rather than a cut-off one. A post keeps its first
  ten distinct tags.

`hashtags::parse` (Rust) and `resources/js/lib/hashtags.ts` implement this rule twice, character
by character. The server stores what `parse` finds. The browser links what `segments` finds, so a
link always leads to a tag that exists. Rust's `char::is_alphanumeric` and JavaScript's
`[\p{Alphabetic}\p{N}_]` are the same Unicode classes. Both files say to change them together,
and the Rust unit tests list the tricky cases.

### Storing and counting

`publish` stores a post's tags inside its own transaction, in one statement:

```sql
WITH tags AS (
  INSERT INTO hashtags (name, posts_count, last_used_at, created_at)
  SELECT name, 1, now(), now() FROM unnest(string_to_array($1, ',')) AS name ORDER BY name
  ON CONFLICT (name) DO UPDATE SET posts_count = hashtags.posts_count + 1, last_used_at = now()
  RETURNING id)
INSERT INTO post_hashtags (hashtag_id, post_id, created_at) SELECT id, $2, now() FROM tags
```

`ORDER BY name` makes two posts that share tags lock them in the same order, so they never
deadlock.

`posts_count` counts the posts with the tag that **staff haven't removed**:

- Deleting a live post takes its tags off. The post's row is locked first, so a removal landing
  at the same moment can't take them off twice.
- Removing takes them off, and restoring puts them back.

A banned author's posts still count until they are removed. That is a known simplification; the
tag page itself skips them.

The tag's name column is `COLLATE "C"`: byte order. The Desk's prefix search is a range,
`name >= 'fri' AND name < 'fri' || U+10FFFF`, which the unique index answers even under a cached
generic plan. A `LIKE 'fri%'` with a parameter would not.

### The tag page

`/tags/{tag}` is public, like a profile. It lists the tag's posts newest first, read from
`post_hashtags`' primary key backwards. Removed posts and banned authors are filtered before the
`LIMIT` (the same lesson as the home feed's `visible_author!`).

The page brings strangers' posts to you unasked, so it uses the home feed's stricter shield
(`Cover::UnseenEpisodes`): an unmarked post about an episode you haven't watched arrives covered,
and a guest's shield covers every recent episode.

An address is normalised the way text is: `/tags/Frieren` and `/tags/frieren` are one page, and
`/tags/12` or a 60-character name is a 404 without touching the database.

### Hiding abusive tags

Staff with `content.moderate` find tags in **The Desk → Tags** (prefix search, newest first,
"Hidden" tab) and hide one with a reason. Hiding and its audit entry (`tag.hidden`, `tag.shown`)
commit together or not at all.

A hidden tag keeps its posts (moderating posts is a separate job), but its page answers 404 on
both doors. Unknown tags answer exactly the same, so the page never confirms that staff hid one.
It will also never trend on Explore (chapter 15). The text of a post still shows `#tag` as
written; the link leads to the 404.

## 4. Edge cases (rulebook §3)

| Ask | Answer here |
|---|---|
| Nothing there yet? | `/saved` says how to save, a tag with nothing visible says what shows up there, the Desk says tags appear as fans use them |
| Signed out, suspended, banned? | Guests see counts and are sent to sign in to react or save; tag pages are public. Suspended fans are signed out and their tokens refused (tested on both doors). Banned authors' posts can't be reacted to, saved or found by tag |
| Author removed or banned? | Their posts drop out of saved lists and tag pages before the `LIMIT`; reactions on them stay in the counts and come back with a restore |
| Two requests at once? | One upsert decides; counts move in kind order; double taps change nothing (tested) |
| End of a list, cursor row deleted? | Keyset on `id <`; a deleted save or post just isn't there, and the next page starts below it |
| Long, CJK, right-to-left? | Tags are any script's letters (`#推しの子`, `#呪術廻戦`), up to 50 characters; names wrap on narrow screens; text direction marks were already stripped from posts (chapter 09) |
| Rate limited? | `reactions` 60 a minute and 2,000 a day, `saves` 30 a minute and 500 a day, Desk hiding in `moderation`; the website shows the `Retry-After` wait and undoes the guess |
| Old app, new API? | Only new fields and routes |
| Reduced motion, keyboard, screen readers? | The picker is buttons with `aria-pressed` and names; Escape returns focus; transitions follow both motion switches |

## 5. For the app (`/api/v1`, token auth)

| Method | Path | Returns |
|---|---|---|
| POST | `/posts/{post}/reaction` `{kind}` | `{mine, counts}` after the change |
| DELETE | `/posts/{post}/reaction` | `{mine: null, counts}` |
| POST | `/comments/{comment}/reaction` `{kind}` | `{mine, counts}` |
| DELETE | `/comments/{comment}/reaction` | `{mine: null, counts}` |
| POST | `/posts/{post}/save` | `{saved: true}` |
| DELETE | `/posts/{post}/save` | `{saved: false}` |
| GET | `/saved?before=` | `{posts, next}`, newest saved first; `next` is the save cursor |
| GET | `/tags/{tag}?before=` | `{tag: {name, posts_count}, posts, next}`; 404 for hidden or unknown |

## 6. Seeds and speed

- **Seeds:** `social::seed` reads tags out of the seeded posts with `parse` (a few templates carry
  `#sakuga`, `#rewatch`, `#推し活` and so on), adds skewed reactions and about one fan in four
  saving a few posts. The demo fan saves six. The same seed gives the same rows (tested).
- **Benchmarks:** `saved` (`/saved` as the demo fan) and `tag` (`/tags/{busiest tag}` as a
  guest), budget p95 60 ms and 1,000 requests a second, results in
  `benchmarks/results/2026-12-03-saved+tag/`. That run is **not a fair measure**: other tracks
  were benchmarking at the same moment and the load average climbed from 15 to 53, so the medians
  (231 and 163 requests a second) are what was left of ten cores. One request at a time, at that
  same load, the tag page answers in 1.6 ms (median of 15) and `/series` in 1.2 ms. Rerun both on
  a quiet machine before judging them against the budget.
- **Plans on the showcase data:** the tag page reads 108 buffers and the saved page 37, both
  index-only or index scans with no heap fetches. The counts for a page of 20 posts read 20.
