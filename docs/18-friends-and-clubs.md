# Friends and clubs

Fans don't only follow strangers with good taste. They follow back the people they talk to, and
they gather around a show in clubs. This chapter builds both: friends, which need no table at all,
and clubs, which need four tables and one rule that every reader of posts obeys.

## Friends: a relationship nobody stores

A friend on Koma is someone you follow who follows you back. There's no `friends` table. A
friendship is two rows in `follows` pointing at each other:

```sql
SELECT f.followee_id
FROM follows f
JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id
WHERE f.follower_id = $1
```

Storing it would mean keeping a second copy of something `follows` already says, and every follow
and unfollow would have to update both in one transaction or the two would disagree. Deriving it
means a friendship begins the moment the second follow lands and ends the moment either side
unfollows, with no code to forget. The join is cheap because `follows` has the two indexes it
needs: the primary key `(follower_id, followee_id)` answers "who do I follow", and
`(followee_id, created_at)` answers "who follows me".

Is a friends list private? A person's followers and the people they follow are both public pages
already, so anyone can work out who appears on both. Hiding the friends tab would only pretend
otherwise. `/@handle/friends` sits beside followers and following
([`src/http/handlers/profile_friends.rs`](../src/http/handlers/profile_friends.rs)), and
`/friends` is your own list with suggestions
([`src/http/handlers/friends.rs`](../src/http/handlers/friends.rs)). Neither takes a user id, so
there's no id to change to read someone else's: `/friends` always reads the signed-in fan.

### Pages of friends, ordered by when the friendship began

A friendship is as old as the later of its two follows, so the list orders by
`greatest(f.created_at, b.created_at)`. The cursor is that moment and the friend's id, compared as
a row:

```sql
AND (greatest(f.created_at, b.created_at), f.followee_id) < (to_timestamp($2), $3)
ORDER BY greatest(f.created_at, b.created_at) DESC, f.followee_id DESC
```

That's the keyset pagination from [chapter 09](09-posts.md#pages-of-twenty-without-offset), with a
two-column key so two friendships made in the same second never swap places between pages. The
followers page in [`src/actions/follows.rs`](../src/actions/follows.rs) uses the same cursor format,
so the app's "Older" button works the same on all three tabs.

### Suggestions with a reason

"People you might know" is only useful if it says why. Each suggestion carries a reason the page
can put into words ([`src/actions/friends.rs`](../src/actions/friends.rs)):

```rust
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    Friends { count: i64 },                               // "Followed by 3 of your friends"
    Watching { series: String, slug: String, count: i64 }, // "Also watching Frieren and 2 more"
}
```

`#[serde(tag = "kind")]` turns each variant into an object with a `kind` field, which TypeScript
reads as a discriminated union: `reason.kind === 'friends'` narrows the type, so the page can't ask
a "friends" reason for its series.

The first source is friends of friends: people your friends follow that you don't. The second is
people watching the series you've touched most recently. Both have to stay cheap for everyone,
including a fan who follows ten thousand people and one who watches the most popular show on the
site, so each one samples before it counts:

- **Friends of friends** reads your 200 most recent friends, not all of them. Their follows are
  found through the primary key, one index probe per friend.
- **Shared series** reads your five most recent series and, for each, at most 60 other watchers,
  with a `LATERAL` subquery and a `LIMIT` inside it. A series with 100,000 watchers costs the same
  60 index entries as one with 61.

```sql
FROM mine m CROSS JOIN LATERAL (
    SELECT user_id FROM watchlist_entries e
    WHERE e.series_id = m.series_id AND e.status IN ('watching', 'completed') AND e.user_id <> $1
    LIMIT 60) w
```

`LATERAL` lets the subquery see `m`, the row from the outer query, so it runs once per series with
its own limit. Without it you'd join every watcher of every series and limit afterwards, which is
the expensive part you were trying to avoid.

On the dev seed the demo fan is a worst case (484 follows, 1,507 followers): friends of friends
runs in 7.4 ms and shared series in 5.8 ms with a warm cache. Suggestions are an Inertia deferred
prop, so the friends list paints first and they arrive a moment later.

Two things are never suggested: you, and anyone you already follow (`NOT EXISTS` on `follows`).
Banned fans are dropped when the people are loaded. Since the merge with track B, anyone on the
other side of a block, or muted, is left out of suggestions in the query, and a friends list leaves
out anyone the reader blocked or was blocked by (a blocked fan's own list answers `404`, as their
profile does).

### Seeding friendships

Seeded follows are random, so with 2,000 fans hardly anyone follows back by chance.
[`src/seeding/community.rs`](../src/seeding/community.rs) adds a follow back to about three follows
in ten, chosen from the pair itself, so every machine gets the same friendships:

```sql
INSERT INTO follows (follower_id, followee_id, created_at)
SELECT followee_id, follower_id, created_at + interval '3 hours' FROM follows
WHERE (follower_id * 31 + followee_id * 17) % 100 < 30
ON CONFLICT DO NOTHING
```

Running it twice changes nothing: the follow back of a follow back is the original row, which
`ON CONFLICT DO NOTHING` skips. `koma:seed` runs it at the end, and `koma:seed-community` runs only
the community part, for when you've changed it and don't want to wait for a million fans.

## Clubs: four tables and one reading rule

A club is a place: a name, an address like `/clubs/weekly-watch-party`, who's in it, a notice
board and a feed. The migration
([`database/migrations/2026_12_12_100000_create_clubs.rs`](../database/migrations/2026_12_12_100000_create_clubs.rs))
adds four tables and one column:

| Table | Holds |
|---|---|
| `clubs` | Name, slug, description, `visibility` (`public` or `private`), the series it's about, `members_count`, and a suspension |
| `club_members` | `(club_id, user_id)` and a `role`: `owner`, `moderator` or `member` |
| `club_requests` | Fans asking to join a private club, with a short note |
| `club_notices` | The notice board, pinned notices first |
| `posts.club_id` | A post written in a club, or `NULL` for an ordinary post |

### The owner is a role, guarded by an index

There's no `owner_id` column on `clubs`. The owner is the member whose role is `owner`, and a
partial unique index makes "exactly one" the database's job, not the code's:

```sql
CREATE UNIQUE INDEX club_members_one_owner ON club_members (club_id) WHERE role = 'owner'
```

An `owner_id` column would be a second place to say who owns the club, and the two could disagree
after a half-finished handover. With the role, handing a club over is two updates in one
transaction: the old owner becomes a moderator, then the new one becomes the owner
(`clubs::transfer` in [`src/actions/clubs.rs`](../src/actions/clubs.rs)). If two handovers race,
the second one's promotion breaks the unique index and its transaction rolls back. A second owner
can't sneak in.

The owner can't leave, because a club with no owner would have nobody to hand it on. Leaving
answers "Hand the club to another member before you leave it." instead.

### Who may do what

| | Owner | Moderator | Member | Anyone signed in |
|---|---|---|---|---|
| Read a public club | ✓ | ✓ | ✓ | ✓ (signed out too) |
| Read a private club | ✓ | ✓ | ✓ | Sees that it exists, nothing inside |
| Post in the club | ✓ | ✓ | ✓ | |
| Answer join requests, post notices, remove members | ✓ | ✓ | | |
| Remove a moderator, pick moderators, change settings, hand over | ✓ | | | |

Each handler reads the fan's standing once (`clubs::standing`) and decides from the `Role`, an
`enum` that derives `PartialOrd` so `role >= Role::Moderator` reads like the table. The URLs carry
the club's slug and a member's id, and changing either does nothing useful: every write checks the
signed-in fan's own role in *that* club, and a member id that isn't in the club is a 404. The tests
in [`tests/clubs.rs`](../tests/clubs.rs) try each route as a guest, as an outsider, as a plain member
and as a suspended moderator.

### Joining: one statement, counted once

A public club lets you straight in. The join is an `INSERT … ON CONFLICT DO NOTHING`, and the
member count only moves when a row was really added:

```rust
let added = db::query!(
    "INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, 'member') ON CONFLICT DO NOTHING"
)
.update()
.await?;
if added == 1 {
    db::query!("UPDATE clubs SET members_count = members_count + 1 WHERE id = {club_id}")
        .update()
        .await?;
}
```

A double tap sends two joins. The primary key lets only one of them insert, so the count goes up
by one. Leaving works the same way in reverse. This is the "races are settled by the database"
rule from the rulebook: there's no "are they already a member?" read before the write, because two
requests could both read "no".

A private club takes a request instead. A moderator approves it, which deletes the request and adds
the member in one transaction. The approval checks the fan isn't banned, so a request made before
a ban can't let them in after.

### The reading rule: one place decides

A private club's posts must stay inside through every path: the club page, the post's own page
`/p/{id}`, its comments, the API, search and profiles. If each of those checked membership itself,
one would eventually forget. So none of them do. Every post Koma shows is loaded by
`posts::hydrate` ([`src/actions/posts.rs`](../src/actions/posts.rs)), and that one function joins
the club and the reader's membership:

```sql
LEFT JOIN clubs c ON c.id = p.club_id
LEFT JOIN club_members cm ON cm.club_id = p.club_id AND cm.user_id = {reader_id}
```

Then, for each row:

```rust
if row.club_slug.is_some() && !staff && !is_own && (club_suspended || (club_private && !row.club_member)) {
    continue;
}
```

A post that fails the rule isn't covered or blurred: it's never sent. Comments load their post
through `posts::find` first, so a hidden post's comments 404 with it.

Two feeds go further and leave club posts out entirely, even public ones: a fan's profile and an
episode's discussion (`AND club_id IS NULL`). A club post was written for the club, so it stays in
the club. A member who leaves, or is removed from, a private club loses its posts, their own
included: otherwise the thread under their own post would keep them reading and writing inside the
club. They can still delete their own posts, since deleting looks the post up by its id.

### Pictures in a private club

Post pictures normally live on the public disk, served as plain files (chapter 09). A file on the
public disk has a URL anyone can fetch, so a private club's pictures go to the **local** disk
instead, and `/p/{id}/pictures/{n}` serves them after asking `posts::find` whether this reader may
see the post at all ([`src/http/handlers/clubs/pictures.rs`](../src/http/handlers/clubs/pictures.rs)).
The app uses `/api/v1/posts/{post}/pictures/{n}` with its token.

When an owner turns a public club private, or staff suspend it, the pictures already posted have to
move. `clubs::refresh_pictures` withholds every picture in the club, then releases the ones that may
be public again. `post_pictures::release` now checks the club too, so it never puts a private
club's picture back on the public disk.

### Browsing biggest first, without offsets

`/clubs` lists clubs by size. Sizes repeat, so the cursor is the pair `(members_count, id)` and the
comparison flips the id so ties keep a fixed order:

```sql
WHERE (members_count, -id) < ({count}, -{id})
ORDER BY members_count DESC, id
```

The partial index `clubs_popular_index ON clubs (members_count DESC, id) WHERE suspended_at IS NULL`
serves it, and suspended clubs drop out of the index as well as the list. Search uses a trigram
index on `lower(name)`.

### Addresses that are always free

A club's slug comes from its name: `name.ascii().slug()`, so "Frieren: Beyond Journey's End" becomes
`frieren-beyond-journeys-end`. `ascii()` transliterates other scripts too, so a Japanese name gets
a readable Latin address. A name with nothing that transliterates (emoji only, say), or fewer than
three letters of it, falls back to `club-` and six random characters. `new` and `mine` are reserved
because they'd shadow `/clubs/new`. If the slug is taken, `-2` to `-10` are tried, then random
suffixes, each attempt an `INSERT … ON CONFLICT (slug) DO NOTHING RETURNING id`. Two fans starting
"Mecha hangar" at the same moment get `mecha-hangar` and `mecha-hangar-2`, never an error.

### The Desk: suspend and hand over, audited

Staff with content moderation open `/desk/clubs`, see every club including private ones, and can
suspend one with a reason. A suspended club is a 404 for every fan, its own members included,
until it's lifted. Staff who moderate people can also hand a club to another member, for an owner
who has vanished or broken the rules. Both actions write the audit log inside the same transaction
as the change (`club.suspended`, `club.unsuspended`, `club.owner_transferred`), so there's never a
change without its record.

Every one of these also checks rank (`DeskPolicy::act_on_hosted`): staff must outrank the club's
owner, can't act on a club they own or moderate, and can't hand a club to themselves. Lifting a
suspension takes someone at or above whoever placed it, as restoring a post does.

### Keeping a club in order

- **Taking posts down.** A club's owner and moderators can delete any post in their club, through
  the same `DELETE /p/{id}` the author uses (`PostPolicy::delete`). Nobody else's club, and never a
  post staff removed.
- **Removing someone.** A removal comes with a 30-day ban (`club_bans`, written in the same
  transaction): no joining a public club and no asking to join a private one until it runs out.
  A removed fan also gives up their answers to the club's upcoming events if the club is private.
- **Private stays private.** A private club can't turn public: its members wrote for each other,
  and turning it public would publish all of it. Every save of a private club moves its pictures
  to the private disk again, so a move that failed part-way is finished on the next save.
- **Handing over.** The new owner must be a member and own fewer than ten clubs.

### Edge cases and fallbacks

The rulebook's checklist, answered for clubs:

- **Nothing there yet.** No clubs: the browse page says so and offers "Start a club". A new club's
  feed says "Start the conversation", and its board says "No notices yet".
- **Signed out, suspended, banned.** Signed-out visitors can browse and read public clubs. Every
  write sends them to sign in. A suspended or banned fan is signed out by `account_guard` on their
  next request, and their app token answers 401. A ban also blocks approval and handover to them.
- **Banned, removed or deleted.** A banned fan drops out of the member lists and can't be let in
  or handed the club, but their row stays, so `members_count` stays exact. Posts removed by staff
  are hidden in the club feed as everywhere else. Koma has no account deletion yet. When it
  arrives, it must hand on the clubs the account owns and count its memberships out, because the
  foreign keys' `ON DELETE CASCADE` removes the rows without touching `members_count`.
- **Blocked fans.** Since the merge with track B, a club's member list leaves out anyone on the
  other side of a block from the reader. The manage page still lists them, so moderators can act
  on every member.
- **Twice at once.** Joins, leaves, approvals and slugs are single statements with conflict
  handling. A double-tapped handover can't make two owners.
- **End of a list.** Clubs, members and the club feed use keyset cursors. A deleted cursor row is
  fine, because the cursor holds values, not a row to find.
- **Long or unusual input.** Names are 3 to 60 characters after cleaning, so the length checks
  count characters, not bytes. Descriptions are capped at 500, notices at 120 and 1,000, and join
  notes at 300. Japanese names keep their text and get a transliterated slug.
- **Rate limits.** Starting a club is `club-starts` (3 a minute, 10 a day, and at most 10 clubs
  owned). Every other write is `club-actions` (30 a minute, 600 a day). Both answer 429 with
  `Retry-After`.
- **Old app, new API.** The club endpoints are new in v1, so no older app reads them. Posts gained
  a `club` field, which older apps ignore.

### Seeding clubs

`koma:seed` makes eight themed clubs and one club for each of the most-watched series: twelve on
the dev seed, up to 2,000 on the showcase. One in four series clubs is private. Each club gets an
owner, two moderators and a crowd that shrinks with its rank, plus two notices and five posts, one
of them a spoiler. Every pick comes from the club's rank and the seed. The demo fan owns the weekly
watch party, belongs to the private retro night, and is waiting to be let into one private series
club, so every state is one click away. One public club is suspended, so the Desk's Suspended tab
has something in it.

### The API for the app

| Method and path | Returns |
|---|---|
| `GET /clubs?q=&before=` | A page of clubs, biggest first, and `next` |
| `GET /me/clubs` | The clubs you're in |
| `POST /clubs` | Starts a club: `name`, `description`, `visibility`, `series` |
| `GET /clubs/{slug}` | The club, your `standing`, `readable`, notices, team, and `requests_count` for moderators |
| `GET /clubs/{slug}/posts?before=` | The feed, if you may read it, otherwise 404 |
| `GET /clubs/{slug}/members?before=` | Members, newest first, if you may read the club |
| `PUT /clubs/{slug}` | Settings (owner) |
| `POST`/`DELETE /clubs/{slug}/membership` | Join or ask, and leave or withdraw |
| `GET /clubs/{slug}/requests` | Join requests (moderators) |
| `POST /clubs/{slug}/requests/{user}/approval`, `DELETE /clubs/{slug}/requests/{user}` | Let in or decline |
| `PUT`/`DELETE /clubs/{slug}/members/{user}` | Change a role (owner) or remove a member |
| `POST /clubs/{slug}/notices`, `DELETE /clubs/{slug}/notices/{id}` | The notice board |
| `POST /clubs/{slug}/owner` | Hand the club over (owner) |
| `GET /posts/{post}/pictures/{n}` | A private club post's picture, for members |

Posting in a club is the ordinary `POST /posts` with a `club` slug, so spoiler tags and pictures
work the same way.
