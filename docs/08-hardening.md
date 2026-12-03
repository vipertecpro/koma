# Hardening: what a review found and how each fix works

Before the bonds slice shipped, the whole app was read again as an attacker would read it. Each
finding below names the risk, then the fix and the file it lives in. Every fix comes with a test
that fails without it.

## Phone tokens that end

**The risk.** The app's bearer tokens lasted forever. A token from a lost phone kept working, and
so did a suspended fan's: the web signed them out, the API didn't look.

**The fix.** A token now expires after 90 days unused, and every request moves the date on, in the
same `UPDATE` that finds the token
([`src/services/api_tokens.rs`](../src/services/api_tokens.rs)):

```sql
UPDATE api_tokens SET last_used_at = now(), expires_at = now() + interval '90 days'
WHERE token_hash = $1 AND expires_at > now()
RETURNING user_id
```

One round trip, and an expired token simply matches nothing. The guard then answers only for an
active fan, so a suspension works on the phone the moment it's made, before anything is revoked.
Changing or resetting a password, a suspension and a ban each delete every token the fan has
(`tokens::revoke_all` in [`src/actions/tokens.rs`](../src/actions/tokens.rs)).

**A later fix.** The website puts every write behind a verified email; the API didn't. A script
could register, never verify, sign in from "the app" and post. Email verification is the only
thing that makes an account cost anything, so the API now refuses a token to an account that
hasn't verified its email and picked its interests, and the guard ignores tokens such an account
already has (`User::is_set_up`). Since the app can join and verify on its own
([chapter 24](24-the-api.md)), such an account now gets a `setup` token instead of a refusal: it
opens the verify and welcome endpoints and nothing else.

## Two-step codes that can't be guessed or replayed

**The risk.** A six-digit code has a million values. The sign-in throttle counted per address, so
a botnet could keep guessing one account's code; and a code someone watched being typed worked
again for the rest of its 30 seconds.

**The fix**, in [`src/actions/two_factor.rs`](../src/actions/two_factor.rs):

- **Per account, not per address.** Twenty wrong codes a day lock two-step sign-in for that account
  from everywhere. Laravel for Rust's limiter is a leaky bucket (it refills steadily), so the limit
  is set per day: per minute, a patient attacker would get a fresh guess every few seconds.
- **Each code once.** The account remembers the last time step it accepted. Accepting a code is
  one atomic statement, so two requests racing with the same code can't both win:

  ```sql
  UPDATE users SET two_factor_last_step = $step
  WHERE id = $id AND (two_factor_last_step IS NULL OR two_factor_last_step < $step)
  ```

- **Constant-time comparison** of each candidate code, so response timing says nothing about how
  many digits were right. Since totp-rs 6, `Totp::check` does this itself: it tries the current
  step and one either side and compares each with `constant_time_eq`, so Koma no longer carries
  its own comparison.

## A limit on every write

**The risk.** Only sign-in was throttled. A script could follow 100,000 fans, flood wishes, or
change an email address in a loop.

**The fix.** Named buckets in one place, [`src/routes/throttles.rs`](../src/routes/throttles.rs), each
sized to what a person does by hand: 30 follows a minute and 500 a day, 10 stamps a minute and 100 a
day, 6 account changes a minute and 30 an hour, 30 deletions a minute, 60 moderation actions a
minute and 1,000 a day in The Desk, 120 API requests a minute overall. On the API the
throttle sits after the token guard, so it counts per fan rather than per address, and fans behind
one school network don't share a limit.

## Pictures that can't exhaust memory

**The risk.** A 70-byte PNG can claim to be 30,000 × 30,000 pixels. Decoding it allocates 3.6 GB,
and one upload could take the server down. The same applied to the catalogue's poster thumbnails.

**The fix.** Every picture is decoded through one function with limits set before decoding
([`src/actions/avatars.rs`](../src/actions/avatars.rs)): at most 8,192 pixels a side and 256 MiB.
The `image` crate reads the header, sees the claim and stops. The profile form then stores the new
picture before deleting the old one, so a picture that can't be read leaves the current one in
place. The test uploads exactly that 74-byte file
([`tests/fixtures/huge-header.png`](../tests/fixtures/huge-header.png)).

## Staff act only on people below them

**The risk.** Any moderator could ban an admin or reset an owner's two-step sign-in, and anyone
with "change roles" could make themselves owner.

**The fix.** Roles have a rank: owner 4, admin 3, moderator 2, any other staff role 1, fans 0.
The Desk's policy compares ranks ([`src/models/role.rs`](../src/models/role.rs)):

- Suspending, banning, signing out and resetting two-step need a higher rank than the person's. Equal
  rank is refused, so moderators can't act on each other, and nobody acts on themselves.
- Only an owner can make or remove an owner. Anyone else with "change roles" can hand out only
  roles below their own, to people below them, and edit only roles below their own.
- The last owner can't be removed. Removing an owner first locks every owner's row
  (`FOR UPDATE`), so two owners removing each other at the same moment can't leave Koma with none.

The person page shows the moderation buttons only when the policy would allow them.

## A Content Security Policy with a nonce

**The risk.** If any markup were ever injected into a page, the browser would run its scripts.

**The fix.** Every response carries a policy
([`src/http/middleware/mod.rs`](../src/http/middleware/mod.rs)) in which a script runs only if it
carries this response's random nonce, or was loaded by one that does (`'strict-dynamic'`).
Laravel for Rust adds the nonce to every tag `vite(...)` writes once the middleware calls
`view::use_csp_nonce`, and the one inline script, which applies the saved theme before the page
paints, asks for it with `{{ csp_nonce() }}`. The rest of the policy:

| Directive | Why |
|---|---|
| `img-src` | Koma itself, plus the three hosts artwork is hotlinked from |
| `frame-src https://www.youtube-nocookie.com` | Official trailers and free episodes, in YouTube's own player |
| `frame-ancestors 'none'` | Nobody can frame Koma to trick a click |
| `form-action 'self'`, `base-uri 'none'`, `object-src 'none'` | Injected forms, base tags and plugins go nowhere |
| `style-src 'unsafe-inline'` | React's `style` attributes give each series its colours; styles can't run code |

While Vite's dev server runs locally, its origin is added from `public/hot`. Locally the policy is
sent as `Content-Security-Policy-Report-Only`, because Herd injects its own debugging scripts into
every page; the browser console still lists anything Koma's own pages would break. Tests, staging
and production enforce it. In production the response also sends `Strict-Transport-Security` for a
year.

## Smaller fixes

- **Seeding refuses to run outside local and testing** ([`src/console/seed.rs`](../src/console/seed.rs)):
  it replaces every account, so on a server it would be a wipe.
- **Search and paging are capped**: a search over 100 characters or a page past 500 falls back to
  the default, so neither can make the database scan the whole catalogue.
- **Reduce motion** in Appearance settings now stops the same animations as the system setting,
  through `:root[data-reduced-motion]` rules next to each `prefers-reduced-motion` block.
- **The scaffold's example broadcast channel is gone**; no channel exists until a feature needs one.

## Tests

| Where | What it proves |
|---|---|
| [`tests/api_auth.rs`](../tests/api_auth.rs) | A suspended fan's token answers nothing; a password change signs every phone out; a token unused for 90 days expires and use keeps it alive |
| [`tests/auth.rs`](../tests/auth.rs) | A two-step code works once; twenty wrong codes lock two-step sign-in from any address |
| [`tests/profiles.rs`](../tests/profiles.rs) | A picture declaring a huge size is refused before it is decoded |
| [`tests/desk.rs`](../tests/desk.rs) | Staff act only on people below them; only owners make owners; the last owner stays |
| [`tests/pages.rs`](../tests/pages.rs) | Scripts carry this response's nonce, a new one each time, and nothing may frame Koma |
| [`tests/series.rs`](../tests/series.rs) | A deep page or a huge search falls back to the defaults |
