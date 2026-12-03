# Posts: talking about episodes without spoiling them

Posts are what fans say: a reaction to tonight's episode, a theory, a drawing. A post can be about
an episode, about a whole series, or about nothing in the catalogue, and it can carry up to four
pictures. The hard part isn't storing text. It's making sure a post that gives away episode 12
never reaches someone who has only seen episode 9: not on the page, not in the page source, not in
the preview a chat app draws when the link is shared.

## The tables

[`database/migrations/2026_12_04_090000_create_posts.rs`](../database/migrations/2026_12_04_090000_create_posts.rs)

| Table | Key | What it holds |
|---|---|---|
| `posts` | `id` | Author, text, optional series and episode, the spoiler flag, a picture count, and removal details |
| `post_images` | `(post_id, position)` | Up to four pictures per post: path, size, alt text and average colour |

The rules a post must follow live in the database, so no code path can break them:

| Constraint | Why |
|---|---|
| `char_length(body) <= 2000` | The form checks it too, but a bug or a script can't get round the table |
| `btrim(body) <> '' OR images_count > 0` | Every post says something or shows something |
| `images_count BETWEEN 0 AND 4` | The count the feed shows can't drift past the real limit |
| `episode_number IS NULL OR series_id IS NOT NULL` | An episode number means nothing without its series |
| `FOREIGN KEY (series_id, episode_number) REFERENCES episodes (series_id, number) ON DELETE SET NULL (episode_number)` | Only real episodes can be tagged |

That last one uses a PostgreSQL 15 feature worth knowing. A plain `ON DELETE SET NULL` on a
two-column key would empty both columns when an episode is deleted, and the post would lose its
series too. Naming the column, `SET NULL (episode_number)`, clears only the episode: the post stays
about the series.

### Indexes for the three ways posts are read

```sql
CREATE INDEX posts_author_index  ON posts (user_id, id DESC) WHERE removed_at IS NULL;
CREATE INDEX posts_episode_index ON posts (series_id, episode_number, id DESC)
    WHERE removed_at IS NULL AND series_id IS NOT NULL;
CREATE INDEX posts_removed_index ON posts (id DESC) WHERE removed_at IS NOT NULL;
```

Each is **partial**: it only holds the rows its page shows. The profile and episode feeds never
show removed posts, so those rows aren't in their indexes at all; The Desk's "Removed" tab has a
small index of its own. Smaller indexes stay in memory and are cheaper to update on every insert.

## Pages of twenty, without OFFSET

Feeds are newest first and load twenty at a time. `OFFSET 4000` would make Postgres read and throw
away 4,000 rows to show the next twenty, and a post written while you scroll would shift every page
by one. Instead each page remembers the last id it showed and asks for older ones (keyset
pagination):

```sql
SELECT id FROM posts
WHERE user_id = $1 AND removed_at IS NULL AND id < $before
ORDER BY id DESC LIMIT 21
```

It asks for 21: if the 21st exists there's an older page, and the 20th id becomes the cursor. The
index above answers this by walking straight to `$before`, however deep you are.

On the page, the next twenty are **appended**, not swapped in. Laravel for Rust's
`inertia::merge` marks the prop so the client adds to the list it has
([`src/http/handlers/profiles.rs`](../src/http/handlers/profiles.rs)):

```rust
props! {
    posts => inertia::merge(feed.posts),
    older => feed.next,
}
```

and "Show older posts" asks for just those two props
([`resources/js/components/Post.tsx`](../resources/js/components/Post.tsx)):

```ts
router.reload({ only: ['posts', 'older'], data: { before: older } });
```

The prop is called `older` rather than `next` because the episode page already had a `next`: the
next episode. Two props with one name would have quietly overwritten each other.

## One way to read a post

Every screen that shows posts (profiles, episode pages, the post page, the app's API and The Desk)
goes through one function, `hydrate` in [`src/actions/posts.rs`](../src/actions/posts.rs). Feeds
find the ids; `hydrate` turns ids into what a reader may see, with one joined query for the posts
and one for their pictures, whatever the page size. Having one door means the shield can't be
forgotten by the next page someone adds. (It also takes a `Cover`: what the author marked, the home
feed's stricter rule, or `?show=1`; see [chapter 12](12-home-feed.md#6-the-shield-in-a-feed-that-comes-to-you).)

`hydrate` knows who is reading:

```rust
pub enum Reader {
    Fan(Option<i64>), // a signed-in fan, or a guest
    Staff,            // The Desk: nothing covered, removed and banned included
}
```

and decides three things for each post:

1. **Is it gone?** A removed post exists only for its author (who sees why) and for staff. A
   banned author's posts disappear for everyone else.
2. **Is it covered?** A post marked as a spoiler asks the same rule the episode page uses
   ([`src/actions/spoilers.rs`](../src/actions/spoilers.rs), [chapter 05](05-series-and-the-spoiler-shield.md)):
   about an episode, it's covered until you've watched it or the series' spoiler window (30 days
   by default) has passed since it aired; about a whole series, until you've finished it; about
   nothing in particular, always, until you choose to open it. Your own posts are never covered.
3. **What leaves the server.** A covered post is sent with `body: null` and no pictures. The page
   draws hazard tape over it, ネタバレ注意, with a "Show anyway" link to `/p/{id}?show=1`. The
   text isn't hidden with CSS, where "view source" or a screen reader would find it: it simply isn't
   there until you ask for it.

### A plan worth keeping

The first version of `hydrate` listed the ids with `{...ids}`, which binds one parameter per id
(`IN ($1, $2, … $9)`), and let staff through with `(u.banned_at IS NULL OR $10)`. Benchmarking
found an episode page with nine posts took twice as long as one with none. `EXPLAIN ANALYZE`
showed why:

```
Planning Time: 0.507 ms
Execution Time: 0.098 ms
```

Postgres was spending five times longer **planning** the five-table join than running it, on
every request. A prepared statement normally gets a cached generic plan after five runs, but
every page size was a different statement, and the `OR` made the generic plan look worse than a
fresh one each time, so Postgres kept planning from scratch.

The fix keeps one statement text for every page: the ids travel as a single array parameter,
and staff get their own query instead of an `OR`:

```sql
WHERE p.id = ANY(string_to_array($1, ',')::bigint[]) AND u.banned_at IS NULL
```

After five runs Postgres switches to the cached plan, and planning drops to 0.004 ms. The
nine-post episode page went from 2.07 ms to 0.97 ms per request, about the same as a page with
four posts.

The benchmark then caught the post page going the other way: from 21,000 to 10,000 requests a
second. With one id, Postgres still planned afresh every time (0.42 ms of planning for 0.04 ms of
work). It doesn't know how many ids the array holds, so the cached plan assumes ten. A fresh
plan for exactly one post always looks cheaper, and the cached plan never wins. Saying how many
rows to expect fixes the comparison:

```sql
WHERE p.id = ANY(string_to_array($1, ',')::bigint[]) AND u.banned_at IS NULL
LIMIT $2   -- the number of ids
```

The `LIMIT` never cuts anything, because each post appears once. But the planner now
expects a handful of rows, so the cached plan looks as cheap as a fresh one. Planning
went from 0.42 ms to 0.012 ms, and the post page went back to 21,000 requests a second. The
lesson carries over to any hot query: check `Planning Time`, not just `Execution Time`, and check
it with the smallest input as well as a typical one.

## Pictures

Uploads are the riskiest thing a social network accepts. Each picture goes through `prepare`:

- **Decoded with limits.** A 50 KB file can claim to be 30,000 × 30,000 pixels and ask for 3.6 GB
  of memory when decoded. `avatars::decode` sets the `image` crate's limits (8,192 pixels a side,
  256 MB in all) before reading a byte of pixel data, so such a file is refused, not obeyed.
- **Turned upright.** A phone saves a portrait photo sideways, with an EXIF tag saying which way
  is up. Re-encoding drops the tag, so `decode` reads it first and turns the pixels
  (`ImageDecoder::orientation`, then `DynamicImage::apply_orientation`). Without this every
  portrait photo would be stored lying on its side.
- **Re-encoded.** The picture is redrawn as a fresh JPEG, shrunk to fit 2,048 pixels. What
  arrived is thrown away, and with it the camera's EXIF data, including the GPS position of
  wherever the photo was taken, and anything else hiding in the file.
- **Off the async threads.** Decoding and resizing take tens of milliseconds of pure CPU, so they
  run on `laravel::task::spawn_blocking`, and the server keeps answering other requests meanwhile.
- **Given a colour.** Shrinking the picture to one pixel gives its average colour, stored with it.
  The feed paints that colour in the picture's exact box until the image arrives, so nothing
  jumps as it loads.
- **Named at random.** `posts/{32 random characters}.jpg`: a name can't be guessed from the post
  id, and two uploads can't collide.

Publishing stores the files first, then writes the post and its pictures in one transaction. If
a file can't be stored or the transaction fails, every file already written is deleted again, and
the original error is the one returned. The other order would leave rows pointing at files that
were never written.

A file can still be left behind: the server stops between storing a file and writing its row, or
a delete removes the rows but can't remove a file. `koma:prune-pictures` runs weekly and deletes
files under `posts/` that no `post_images` row points at. It leaves files younger than an hour
alone, because a post being saved right now has its files before its rows.

Alt text travels with each picture (up to 300 characters) and is read out by screen readers; the
composer asks for it under every thumbnail.

## Text

`posts::clean` tidies what a fan wrote before it's checked:

- It drops control characters and the Unicode **bidi override** characters (U+202A–202E,
  U+2066–2069). Those reverse the direction text is drawn in, so a post could show `moc.elpmaxe`
  as `example.com` or make a link look like it goes somewhere else.
- It drops characters that take no space (zero-width space, word joiner, byte-order mark, soft
  hyphen, Hangul fillers). Without that, a post of nothing but U+200B passes "write something"
  and shows as an empty box. The zero-width **joiner** and **non-joiner** stay, because emoji
  like 👩‍👩‍👧 and scripts like Devanagari and Persian need them, but they don't count as something
  written.
- It keeps paragraphs but allows one blank line between them, so a single "x" after 2,000 line
  breaks can't fill every feed it appears in. Long posts are also cut to twelve lines in feeds,
  with a "Show more" button, and comments to eight.

The 2,000-character limit is checked after cleaning, on what the fan typed. The form's own limit
is 4,000, because a browser sends each line break in a form with a picture as two characters, and
a 1,990-character post with twenty paragraphs would otherwise be refused while the composer's
counter says it fits. Links in posts are made clickable on the page with `rel="nofollow ugc noopener
noreferrer"`: search engines are told not to trust them, and the site they lead to learns nothing
about where the reader came from.

## Link previews that can't spoil

When a link to a post is pasted into a chat, the chat app fetches the page and reads its Open
Graph tags. Those are rendered on the server with `head::merge`
([`src/http/handlers/posts.rs`](../src/http/handlers/posts.rs)), and a spoiler gets a description
that gives nothing away and no picture, for whoever shares it:

```rust
if post.spoiler || post.covered {
    return head.description(format!("A spoiler{about}. Open it on Koma when you're ready."));
}
```

## Deleting and removing

These are different acts, so they're different code:

| | Who | What happens |
|---|---|---|
| **Delete** | The author | The row and its pictures are gone for good. Anyone else trying gets a 404, as if the post didn't exist (`Access::deny_as_not_found` in `PostPolicy`) |
| **Remove** | Staff with `content.moderate` | The post is hidden but kept, with who removed it, when and why. Its author still sees it, with the reason. It can be restored |

Removing follows the staff rank rule from [chapter 08](08-hardening.md): a moderator can't remove
an admin's post. Restoring also needs a rank at least the remover's, so a moderator can't undo
what an admin took down. The change and its audit entry (`post.removed`, `post.restored`) are
written in one transaction, so there is never a removal without a record of who made it. The
update is conditional (`WHERE removed_at IS NULL`), so two moderators clicking at once log one
removal, not two.

A removed post stays until staff have reviewed it: its author sees it with the reason but can't
delete it, so the evidence for an appeal or a suspension isn't lost.

### Taking the pictures down too

Hiding the post isn't enough. Its pictures were public files at `/storage/posts/…`, and everyone
who saw the post, every site that embedded one and every link preview that cached one still has
the address. That matters most for exactly the posts staff remove: someone's home address, abuse,
a legal notice.

So removing a post moves its pictures from the public disk to the private one
([`src/actions/post_pictures.rs`](../src/actions/post_pictures.rs)), and the old address answers
404. Restoring moves them back. Banning a fan does the same for all their posts, and lifting the
ban undoes it. Staff still see the pictures through The Desk at
`/desk/posts/{post}/pictures/{position}`, which checks `DeskPolicy::view_posts` and reads the file
from whichever disk it's on.

Each move is safe to repeat (a picture already where it belongs is left alone), and it runs after
the removal commits. If the server stops in between, sending the removal again finishes the job.

## The composer

[`resources/js/pages/Posts/Create.tsx`](../resources/js/pages/Posts/Create.tsx) is plain React and
CSS, no editor or upload kit:

- A text box with a live character count that turns amber near the limit and red past it.
- A picture tray with previews, alt text and remove buttons, checking type and size before upload.
- A series picker: a combobox searching `GET /create/series?q=` as you type (debounced, keyboard
  friendly, `LIKE` wildcards escaped on the server), then the episode list for the series chosen.
- A spoiler switch that turns itself on when you pick an episode, unless you've touched it.

The episode page's "Post about it" opens the composer already about that episode
(`/create?series=…&ep=…`). Posting is limited to 5 a minute and 100 a day per fan, and a request
over 45 MB is refused before it's read.

## On the phone

The API has the same pieces at `/api/v1`: `GET /users/{handle}/posts`,
`GET /series/{slug}/episodes/{number}/posts`, `GET /posts/{id}` (`?show=1` to uncover),
`POST /posts` (multipart, the same fields as the web form) and `DELETE /posts/{id}`. They return
the same `PostCard` JSON the web pages get, so the shield is identical.

The app ([`koma-mobile/app/Http/Controllers/PostController.php`](https://github.com/vipertecpro/koma-mobile/blob/main/app/Http/Controllers/PostController.php))
has the composer, the post screen, and the feeds on the episode, profile and "Me" screens. Its
`KomaApi` makes picture and avatar URLs absolute before they reach the screen.

## Seeding

[`src/seeding/posts.rs`](../src/seeding/posts.rs) writes posts the way the other seeders
do: rows built in memory, streamed in with `COPY`, then one `INSERT … SELECT`. The text comes from a
bank of templates filled in from the catalogue in SQL (`replace(body, '{title}', s.title)`), so
titles never need escaping in Rust. Activity is skewed: most fans never post, a few post a lot,
and the best-watched series get most of the talk. Films only get whole-title posts, so nothing
says "Spirited Away episode 1". A third of episode posts are spoilers, one in about two hundred is
removed by the moderator, and the demo fan writes about the latest episode they've seen of three
shows on their own list. Rows are inserted oldest first, so ids rise with time as they would for
real.

The dev profile makes about 6,000 posts in 0.06 seconds; the showcase profile about half a post
per fan. Seeded posts are text only: nothing generated could be a picture we have the right to
show.

## Benchmarks

Two scenarios in [`benchmarks/scenarios.txt`](../benchmarks/scenarios.txt) measure posts: the
post page, and the episode with the most posts (`{busy_series}`/`{busy_episode}`, looked up at
run time). The app's API isn't load-tested: it allows each fan 300 requests a minute, so one
test client would only measure the limiter. It reads through the same `hydrate` as the pages.

Before and after the plan fixes, on the same laptop (on battery, so treat these as a comparison
rather than a ceiling):

| Page | Before | After |
|---|--:|--:|
| Post (`/p/{post}`) | 21,168 req/s, p95 2.79 ms | 21,206 req/s, p95 2.78 ms |
| Busiest episode | 7,306 req/s, p95 8.67 ms | 9,741 req/s, p95 6.03 ms |
| Episode without posts | 17,105 req/s, p95 3.54 ms | 16,953 req/s, p95 3.49 ms |
| Profile with four posts | 9,011 req/s, p95 6.60 ms | 8,161 req/s, p95 7.10 ms |

Both runs are in [`benchmarks/results/`](../benchmarks/results/). The post page is about the same
as before because its one-id statement already got a cached plan. What matters is that it didn't
lose that plan when the feeds gained theirs. The profile's posts query is now cached too (0.005 ms
of planning), so its lower number isn't this code. The "before" run started on a quieter machine
(a 15-minute load average of 5.5 against 12.7). That's why rule 7 in the
[benchmarks README](../benchmarks/README.md) records the load with every result.

## Tests

| Where | What it proves |
|---|---|
| [`tests/posts.rs`](../tests/posts.rs) | A post about an episode with a picture, re-encoded and stored; text or a picture required, and only real episodes; an unreadable picture stores nothing; a spoiler covered until the episode is watched, with no text sent and none in the preview; a whole-series spoiler waiting until the series is finished; only the author deletes, pictures included; staff remove only below their rank, restore, and the author still sees why; a banned author's posts vanish; the app posts, reads and deletes; profiles page twenty at a time |
| [`koma-mobile/tests/Feature/PostTest.php`](https://github.com/vipertecpro/koma-mobile/blob/main/tests/Feature/PostTest.php) | The app's composer sends text, pictures and alt text as multipart; the post screen asks to uncover only on request; deleting; validation errors come back to the form |
