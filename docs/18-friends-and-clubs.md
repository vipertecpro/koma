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
Banned fans are dropped when the people are loaded. Blocking arrives with the safety work, and the
places it must filter are marked `// track B: block filter goes here`.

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
