# Pages and verification

A fan profile is one person. A studio, an artist who posts under a pen name, or the crew behind a
convention is something else: several people speak for it, and fans want to know it's real. This
chapter builds pages for them, lets a page's managers post as the page, and adds a badge that staff
give after checking. Most of it reuses chapter 18's clubs; the new ideas are speaking as someone
else without giving yourself away, and a badge that can't be swapped onto a different name.

## Four tables and one column

```text
pages               slug, name, kind, about, website, followers_count,
                    verified_at/by, suspended_at/by, suspension_reason
page_managers       (page_id, user_id) primary key, role: owner | manager
page_follows        (page_id, user_id) primary key
page_verifications  page_id, requested_by, evidence, status, reviewed_by, note
posts.page_id       the page a post speaks as
```

[`2026_12_12_110000_create_pages.rs`](../database/migrations/2026_12_12_110000_create_pages.rs)
puts the rules in the database, where no code path can skip them:

- `kind IN ('studio', 'creator', 'fan_group')` and a slug shape check.
- `website ~ '^https://'`, so a `javascript:` or plain `http:` address can't get in even if a
  handler forgets to check.
- `page_managers_one_owner`: a unique index on `page_id WHERE role = 'owner'`. Two handovers at
  once can't leave two owners.
- `page_verifications_one_pending`: a unique index on `page_id WHERE status = 'pending'`. A page has
  at most one request waiting, however fast the owner taps.
- `posts_one_place CHECK (club_id IS NULL OR page_id IS NULL)`: a post goes in a club or on a page,
  not both. The handler says so politely first (`posts_place` in
  [`handlers/posts.rs`](../src/http/handlers/posts.rs)); the check is there for the day it doesn't.

## Who may do what

| | Fan | Manager | Owner | Staff |
|---|---|---|---|---|
| Read the page and its posts | yes | yes | yes | yes, even suspended |
| Follow | yes | yes | yes | |
| Post as the page | | yes | yes | |
| See who runs it | | yes | yes | yes |
| Step down | | yes | | |
| Edit, add and remove managers, hand over | | | yes | |
| Ask for the badge | | | yes | |
| Give or remove the badge | | | | people.verify |
| Suspend | | | | content.moderate |

`pages::standing` reads one row from `page_managers` and the follow, and two handler helpers turn
it into answers ([`handlers/pages.rs`](../src/http/handlers/pages.rs)): `managing` is a 404 for
anyone who isn't on the team, so a stranger can't even learn that `/pages/{slug}/manage` exists for
them, and `owning` is a 403 for a manager who tries an owner's job. Both are a 404 while the page
is suspended. The website and the API share them.

## Speaking as the page

A post made as a page has its writer in `posts.user_id`, like any post, plus `page_id`. Who wrote
it is private: the point of a page is that the studio speaks, not the intern. `posts::hydrate`, the
one function every post passes through (chapter 18), swaps the author:

```rust
author: match (&row.page_name, staff || is_own) {
    (Some(page_name), false) => Author {
        name: page_name.clone(),
        handle: String::new(),
        avatar_url: None,
        verified: row.page_verified.unwrap_or(false),
    },
    _ => Author { name: row.author_name.clone(), handle: row.author_handle.clone(), /* … */ },
},
```

Because the swap happens on the server, the writer's handle is never in the response, the HTML or
the API. A test fetches the page, the post and the API feed as a guest and as another fan and checks
that the manager's handle appears in none of them. The writer still sees their own name, and staff
see who really posted.

The web `Post` component links a page post's header to `/pages/{slug}` and shows no `@handle`. The
badge on a page post is the page's, not the writer's.

Page posts stay on the page. A manager's profile and an episode's discussion leave them out
(`AND page_id IS NULL`), the same way they leave out club posts.

## Managers: a limit the database keeps

A page has at most ten people on its team. Counting first and inserting second lets two adds slip
in together, so the add is one statement:

```sql
INSERT INTO page_managers (page_id, user_id, role)
SELECT {page_id}, {user_id}, 'manager'
WHERE (SELECT count(*) FROM page_managers WHERE page_id = {page_id}) < 10
ON CONFLICT DO NOTHING
```

No row means either they were already there (fine) or the team is full (a validation error on
`handle`). Removing a manager deletes `WHERE role <> 'owner'`, so the owner can't be removed, even
by themselves: the owner hands the page over first. A handover locks the new owner's row, demotes
the old owner and promotes the new one in one transaction, and only to someone already on the
team.

## Following, counted once

`follow` and `unfollow` each run one insert or delete with conflict handling, and only change
`followers_count` when a row actually moved, in the same transaction. Ten taps of "Follow" make one
follow and one count. The API uses `PUT` and `DELETE /pages/{slug}/follow`, so an app that retries
after a dropped connection lands in the same place.

## The badge

The owner sends evidence: a link from the studio's official site, a post on another account that
names the Koma page. Staff with `people.verify` (the same permission as a person's badge) read it
in the Desk and approve or decline with a note the owner sees.

```sql
UPDATE page_verifications SET status = {status}, reviewed_by = {staff_id}, reviewed_at = now()
WHERE page_id = {page_id} AND status = 'pending' RETURNING id
```

If two staff answer at once, one update finds the row and the other finds nothing, so the second
sees "That request was already answered." The page's `verified_at` and the audit entry
(`page.verified` or `page.verification_declined`) are written in the same transaction.

### A badge belongs to a name

Staff checked "Paper Crane Animation, a studio". If the owner could then rename it to anything,
the badge would vouch for a name nobody checked. So saving the details
([`pages::update`](../src/actions/pages.rs)) locks the page row and, if the name or kind changed:

- takes the badge off a verified page, and
- withdraws a request that's still waiting, so staff can't approve a name they never saw.

Handing the page to another manager ([`pages::transfer`](../src/actions/pages.rs)) does the same,
so a verified name can't be sold on; the new owner must own fewer than five pages.

The lock matters: without it, staff approving at the same moment as a rename could put the badge on
the new name. The about text and website change freely. The slug never changes on a rename, so
links keep working.

## Suspension

Staff with content moderation suspend a page with a reason (`page.suspended`, audited in the same
transaction). A suspended page is a 404 for everyone but staff, its own team included: the page,
`manage`, every write, and its posts through `/p/{id}`, comments and the API. `posts::hydrate`
drops page posts when `pg.suspended_at` is set, so there's no path to forget. As with clubs, the
one exception is whoever wrote a post, who can still open their own at `/p/{id}`. Nobody can post
as the page until it's lifted.

Pictures follow the rule from chapter 18. Suspending runs `refresh_pictures`: every picture on the
page moves to the local disk, and `post_pictures::release` puts back only those whose club and page
are both open. Lifting the suspension releases them again.

## Browsing

`/pages` lists pages most-followed first, filtered by kind and by name. The cursor is
`followers_count:id`, and `pages_popular_index (followers_count DESC, id DESC) WHERE suspended_at
IS NULL` serves the order:

```sql
WHERE kind = ANY(string_to_array({kinds}, ','))
  AND (followers_count, id) < ({count}, {id})
ORDER BY followers_count DESC, id DESC
```

The kinds go in as one comma-separated string rather than a different query per filter, so "all
pages" and "studios only" share one cached plan (chapter 18's plan-cache lesson). A Rust `Vec`
doesn't bind as a Postgres array through `db::query!`. The first version tried that and Postgres
answered "op ANY/ALL (array) requires array on right side", so `string_to_array` it is.

## The Desk

`/desk/pages` lists every page newest first with tabs for **Asking for the badge**, **Verified**
and **Suspended**. Either permission opens it: verifiers come for the queue, moderators for the
rest. Each page shows its managers (staff may see who runs a page), the evidence for every request,
and its latest posts even while suspended. Buttons appear only for what the viewer's role allows,
and the server checks again. Removing a badge needs a reason and writes `page.unverified`.
Every Desk action checks rank too: staff must outrank the page's owner, and nobody reviews, suspends
or lifts a page they manage. Lifting a suspension takes someone at or above whoever placed it.
A page's owner can also delete any post written as the page, a former manager's included.

## Edge cases and fallbacks

The rulebook's checklist, answered for pages:

- **Nothing there yet.** No pages: the list says so and offers "Make a page". A new page's feed
  invites its managers to post; fans are invited to follow. The Desk's empty tabs say what would
  show there.
- **Signed out, suspended, banned.** Visitors browse and read. Following, making and running pages
  sends them to sign in. A suspended or banned fan is signed out by `account_guard`, and their
  token answers 401. A test tries every write route and every API route as a guest and as a
  suspended owner. Banned fans drop out of the team list and can't be added or handed the page.
- **Removed or deleted.** A post removed by staff is hidden on the page as everywhere. Koma has no
  account deletion yet; when it does, an owner's pages must be handed on or closed, and their
  follows counted out, because `ON DELETE CASCADE` deletes rows without touching
  `followers_count`.
- **Blocked fans.** A page has no person behind it to block, so a page's posts are not hidden by
  blocks or mutes between fans: hiding them would tell a fan who manages the page. For the same
  reason a mention in a page's post notifies nobody, since the bell names who mentioned you.
- **Twice at once.** Follows, manager adds, handovers, requests and reviews are single statements
  or locked transactions, with unique indexes behind them.
- **End of a list.** Pages and page posts use keyset cursors. A cursor that doesn't parse is the
  first page, and one that points past the end is an empty list.
- **Long or unusual input.** Names are 2 to 60 characters after cleaning, about is 1,000 and the
  website 200, counted in characters. Other scripts get a transliterated slug (`雲スタジオ`
  becomes `yun-sutazio`); Arabic and other right-to-left names keep their text, and the layout
  wraps rather than overflows.
- **Time zones.** Everything is stored in UTC and sent as ISO 8601. The website shows relative times
  ("3 days ago"), the Desk shows UTC.
- **Outside services.** None. The website address is shown as a link with
  `rel="nofollow ugc noopener noreferrer"` and is never fetched by the server, so there's no preview
  to fail or to be used for server-side request forgery.
- **Rate limits.** `page-starts` (3 a minute, 10 a day, at most 5 pages owned), `page-actions` (30
  a minute, 600 a day) and `page-verifications` (3 an hour, 5 a day, because staff read every one).
  Each answers 429 with `Retry-After`.
- **Expired token, no network.** The app gets 401 and signs in again. Follows are `PUT` and
  `DELETE`, so a retried request changes nothing twice.
- **Old app, new API.** The page endpoints are new. Posts gained a `page` field, which older apps
  ignore, but a page post's `author.handle` is now empty. An older app shows the page's name with a
  bare `@`, and tapping it finds no profile. That's cosmetic, and safer than putting the page's slug
  in `handle`, where an old app would link to whichever fan has that handle.
- **Decisions waiting for the owner.** Applied defaults: managers are private and page posts show
  as the page; renaming or re-kinding a verified page drops the badge and withdraws a waiting
  request; page posts stay out of profiles and episode feeds; the badge uses `people.verify` and
  suspension uses `content.moderate`; 5 owned pages and 10 managers.
- **Accessibility.** The kind picker is a real radio group with a legend. Follow is a button with
  `aria-pressed`. The badge has the accessible name "Verified". Every colour comes from the design
  tokens, so light and dark both work. The one animation, the follow pop, goes through `pop` from
  `@koma/ui`, which honours both reduced-motion switches.

## Seeding pages

`koma:seed` makes thirteen hand-written pages, every one of them invented: four studios, four
creators and five fan groups. Four are verified, three are waiting for staff, one was declined and
one is suspended for linking to pirated streams. Then a creator page or a fan circle is made for
some fans (20 on the dev seed, up to 1,500 on the showcase), named after the fan and addressed by
their handle. Each page gets an owner, up to two managers, followers that thin out down the list,
and posts as the page. The demo fan owns Midnight Screening Crew, which is waiting for its badge,
helps run Paper Crane Animation, and follows the first five pages, so every state is a click away.

## The API for the app

All under `/api/v1`, with a token.

| Method and path | Returns |
|---|---|
| `GET /pages?q=&kind=&before=` | A page of `PageCard`s, most-followed first, and `next` |
| `GET /me/pages` | The pages you manage |
| `POST /pages` | Makes a page: `name`, `kind`, `about`, `website`. Returns `{ page }` |
| `GET /pages/{slug}` | `{ page, standing }`; 404 while suspended |
| `GET /pages/{slug}/posts?before=` | The page's posts, as the page, and `next` |
| `PUT /pages/{slug}` | Edits (owner): `{ page, unverified, request_withdrawn }` |
| `PUT`/`DELETE /pages/{slug}/follow` | `{ following, followers_count }` |
| `GET /pages/{slug}/managers` | `{ data, verifications }`, for the team only |
| `POST /pages/{slug}/managers` | Adds a manager by `handle` (owner): `{ data }` |
| `DELETE /pages/{slug}/managers/{user}` | Removes a manager (owner) or steps down: `{ ok }` |
| `POST /pages/{slug}/owner` | Hands the page to another manager (owner): `{ ok }` |
| `POST /pages/{slug}/verification` | Asks for the badge with `evidence` (owner): `{ verifications }` |

Posting as a page is the ordinary `POST /posts` with a `page` slug.
