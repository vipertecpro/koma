# The API: one contract for the website's twin

Koma is two products. The website is Inertia pages served by the same Rust server that owns the
database. The phone app is a separate NativePHP program that never sees the database or the
website's code: everything it knows, it learns from `/api/v1`. This chapter is about that contract:
how the app proves who it is, how long that lasts, how lists page, what errors look like, how fast
it may go, and how each endpoint reuses the website's own rules instead of growing a second copy.

The rule behind all of it is in [`parity.md`](parity.md): a feature is done when a fan can use it on
the website **and** in the app.

## Versioning

Every route lives under `/api/v1` ([`src/routes/api.rs`](../src/routes/api.rs)). Inside a version
the contract only grows: new endpoints, new optional fields, new values the app can ignore. A
field is never renamed, removed or given a new meaning in `v1`; that would break phones that haven't
updated yet, and app stores take days to ship a fix. A change that can't be made by adding goes in
`/api/v2`, next to `v1`, until no supported app calls the old one.

`GET /api/v1/meta` answers without a token. It names the API (`"api": "v1"`), the server's version
and the Browse menu, so the app can check what it's talking to before it signs in.

## Tokens

### Getting one

Signing in and finishing joining return the same shape:

```http
POST /api/v1/tokens                 { email, password, device_name, code? }
POST /api/v1/accounts/verification  { email, code, device_name }

→ { "token": "koma_…", "user": { … }, "setup": { "step": "welcome" | "done", … } }
```

Joining itself returns no token. `POST /accounts` takes the website's form and answers `202`
`{ message }`, the same sentence whether the address was free or already has an account
([`accounts::join`](../src/actions/accounts.rs)). A free address gets a new, unverified account and
a six-digit code. A taken one gets an `AddressInUse` email telling its owner someone tried. Only the
emailed code, sent back to `POST /accounts/verification`, gets the first token. So **an unverified
account never holds a token**, and joining can't be used to learn which addresses are on Koma.
Signing in to an account that never verified its email answers `403` with no token and sends a
fresh code. The password was right, so that reveals nothing new.

The website follows the same steps: `/join` sends everyone to `/join/verify`, keeps the address in
the session, and signs the fan in only when the code comes back.

The app keeps the token in the phone's secure storage and sends it on every request as
`Authorization: Bearer koma_…`. The server keeps only its SHA-256 hash
([`src/actions/tokens.rs`](../src/actions/tokens.rs)), so a copy of the database hands out no working
tokens. Signing in with two-step on needs the authenticator `code` in the same request; there is no
half-signed-in token waiting for it.

### Two scopes

Email verification is what makes an account cost something. On the website, every write sits
behind the [`onboarded`](../src/http/middleware/mod.rs) middleware, which sends an unverified fan to
`/verify`. The API needs the same rule without redirects, so each token row has a **scope**
([`database/migrations/2026_12_14_090000_add_scope_to_api_tokens.rs`](../database/migrations/2026_12_14_090000_add_scope_to_api_tokens.rs)):

| Scope | Issued to | Accepted by | Lifetime |
|---|---|---|---|
| `full` | an account that is set up (verified email, welcome steps done) | every endpoint | 90 days, moved on by each use |
| `setup` | a verified account still in the welcome steps | `GET /me/setup`, `POST /me/verification`, `…/resend`, the two welcome steps, `DELETE /tokens/current` | 24 hours from issue, never moved on |

`tokens::issue` picks the scope from the account, so no caller can hand a full token to an account
that hasn't verified its email. Two request guards read the scope
([`src/services/api_tokens.rs`](../src/services/api_tokens.rs)). The everyday one finds, checks and
extends a token in one statement:

```sql
UPDATE api_tokens SET last_used_at = now(), expires_at = now() + interval '90 days'
WHERE token_hash = $1 AND expires_at > now() AND scope = 'full'
RETURNING user_id
```

and then also refuses a suspended or banned fan, or an account that isn't set up (one from before
codes came first). The setup guard takes either scope from any active account, so a fan proving a
new email address does it from the phone they're already signed in on. It extends only full tokens:

```sql
expires_at = CASE scope WHEN 'full' THEN now() + interval '90 days' ELSE expires_at END
```

### A token never gains rights in place

When the last welcome step finishes (or a verification code completes setup),
[`tokens::upgrade`](../src/actions/tokens.rs) deletes the setup token and issues a full one, which the
response carries once as `token`. It's the API's version of regenerating the session id at login:
whatever might have seen the weak token never holds the strong one. The delete runs first and the
new token is issued only if it removed a row, so two requests racing with the same setup token
can't both come away with a full token.

### How tokens end

| Event | What happens |
|---|---|
| A full token goes unused for 90 days | It stops matching (`expires_at > now()`) |
| A setup token reaches 24 hours | The same |
| `DELETE /tokens/current` | This phone signs out |
| `DELETE /me/devices/{id}` | One of the fan's phones signs out; another fan's id is a 404 |
| Password changed or reset, suspension, ban | `tokens::revoke_all`: every phone signs out |
| A new email address asked for | `tokens::revoke_others`: every other phone and every browser signs out |

Changing the password from the app (`PUT /me/password`) revokes every token, the asking phone's
included, then issues that phone a fresh one in the answer. The app swaps it in; every other
phone, an attacker's included, is out.

## Errors

The API always answers in JSON, and the status says what kind of problem it is:

| Status | Meaning | The app's move |
|---|---|---|
| `401` | No token, an expired or revoked one, or a setup token on a full endpoint | Sign in again, or finish setup |
| `403` | Signing in to an account whose email isn't verified yet (a new code was sent) | Show the code screen |
| `404` | Not found, **or not yours to see**: another fan's device, a banned fan's watchlist | Show "not found" |
| `409` | The request doesn't fit the account's state (two-step is already on, no setup is waiting for this phone), or the same change is already running (a double tap) | Refresh `GET /me/security` |
| `422` | Validation: `{ "message": …, "errors": { "field": ["…"] } }` | Show each message under its field |
| `429` | Too many attempts; `Retry-After` says how long | Wait, then try again |

Koma answers 404 where a 403 would confirm that something exists. A fan who tries another fan's
device id learns nothing about whether it exists, exactly as The Desk answers 404 to people without
access.

## Rate limits

Every write has a named bucket in [`src/routes/throttles.rs`](../src/routes/throttles.rs), and the
website and the API use the same function, so a fan has one allowance however many clients they
use. On token routes the throttle sits **after** the guard, so it counts per fan; fans behind one
school network don't share a limit. On routes without a token it counts per address.

| Bucket | Limit | Routes (web and API) |
|---|---|---|
| `join` | 10 a minute per address | `/join`, `POST /accounts` |
| `verify` | 6 a minute per fan, or per address before signing in | `/verify`, `/join/verify`, `POST /me/verification`, `POST /accounts/verification` |
| `verify-resend` | 3 a minute per fan, or per address before signing in | `/verify/resend`, `/join/verify/resend`, `POST /me/verification/resend`, `POST /accounts/verification/resend` |
| `forgot` | 4 a minute per address | `/forgot`, `POST /password-reset-links` |
| `password-resets` | 6 a minute per address | `/reset`, `POST /password-resets` |
| `profile-changes` | 10 a minute, 60 an hour | `/welcome/*`, `/settings/profile`, `POST /me/onboarding/*`, `POST /me/profile` |
| `account-changes` | 6 a minute, 30 an hour | email, password, two-step, recovery codes, devices, browsers |
| `channel-grants` | 30 a minute per fan | `POST /broadcasting/auth` on both doors |
| `api` | 300 a minute | every token request, as a backstop above the message buckets' 220 a minute |

A throttle refills and counts per address or per fan, so it can't be the only defence for a secret
with a million values. Verification codes are also limited **per account**, whoever asks and from
wherever ([`src/actions/verification.rs`](../src/actions/verification.rs)):

- a code works once, and five wrong guesses delete it;
- an account is sent at most ten codes a day; past that, asking quietly sends nothing, so Koma
  can't be used to flood an inbox;
- thirty wrong guesses a day stop every code until the next day, which keeps the odds of guessing
  an unread code at 30 in a million a day.

The counts use `cache::increment_or_add`, which is atomic. Guesses sent in parallel are each compared
before their count lands, so a burst can try a few more than five on one code; the six-a-minute
bucket and the daily cap bound that. Two-step codes have the per-account daily limit from
[chapter 8](08-hardening.md).

## Lists page by keyset cursors

A list answers `{ "data": [...], "next": "…" | null }`. To get the next page the app sends the
`next` value back as `?before=`. The cursor is opaque to the app; to the server it's the sort key of
the last row it sent. A fan's watchlist sorts by when each line last changed, then by series id, so
the cursor is those two values ([`watchlist::lines`](../src/actions/watchlist.rs)):

```sql
SELECT series_id, status, progress, score, (extract(epoch FROM updated_at) * 1000000)::bigint
FROM watchlist_entries
WHERE user_id = $1
  AND (updated_at, series_id) < (to_timestamp($secs) + $micros * interval '1 microsecond', $id)
ORDER BY updated_at DESC, series_id DESC
LIMIT 51
```

Two details matter. The row comparison `(a, b) < (x, y)` walks the `(user_id, updated_at)` index
straight to the cursor, so page fifty costs what page one does. And the time travels as whole
microseconds, split into seconds and the remainder, never as one floating-point number: a `float8`
holds about 16 significant digits, and seconds-since-1970 with six decimals needs 16, so a float
cursor can land a microsecond off and repeat or skip the row on the page boundary. A cursor that
doesn't parse starts from the top rather than failing.

## One action serves both

The website's handlers return redirects and Inertia pages; the API's return JSON. Everything else,
the form, its rules and the work, is shared, so the app can do only what the website allows. Take
changing an email address. The form lives in [`src/actions/accounts.rs`](../src/actions/accounts.rs):

```rust
#[laravel::input]
#[validate(authenticated)]
pub struct ChangeEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, current_password)]
    pub password: Password,
}
```

`current_password` reads the signed-in fan from the session on the website and from the request
guard on the API, so the same struct validates both. There's deliberately no `unique` rule: a taken
address gets the same answer as a free one, and its owner is emailed instead of being sent a code.
The website handler ([`settings/email.rs`](../src/http/handlers/settings/email.rs)) and the API
handler ([`api/settings/email.rs`](../src/http/handlers/api/settings/email.rs)) each call
`accounts::change_email`, sign out every other device, and differ only in what they send back.

`change_email` never replaces the address. It stores the new one in `users.pending_email` and sends
the code there. The account stays verified on its old address, which is where password resets
still go, until the code comes back. Then
[`verification::confirm`](../src/actions/verification.rs) swaps the two in one statement:

```sql
UPDATE users SET email = pending_email, pending_email = NULL, email_verified_at = now()
WHERE id = $1 AND pending_email = $2
  AND NOT EXISTS (SELECT 1 FROM users other WHERE other.email = $2)
```

Each code is stored next to the address it went to (`$2`). If two requests race and the row ends up
asking for a different address than the code in hand, the code moves the account nowhere. A typo
strands nothing: the fan just asks again, or asks for their current address to cancel.

Where the website kept state in its session, the state moved to the server so both clients can use
it. Two-step setup used to park the new secret in the browser session until the first code came
back. The app has no session, so the secret now waits in the cache, encrypted with
`crypt::encrypt_string`, for fifteen minutes ([`actions::two_factor::begin_setup`](../src/actions/two_factor.rs)).
It's marked with whoever started it (`Starter::Session(id)` or `Starter::Token(id)`), and only they
can read it or confirm it. Another session of the same account, a stolen one for instance, sees no
setup waiting.

Where a framework helper needs a session, the API does the same job by hand and says why.
`Auth::update_password` keeps the current browser signed in by refreshing its session's password
fingerprint; the API has no session to refresh, so `accounts::store_password` stores the new hash
(which already signs every browser out, since their fingerprints no longer match), revokes every
token and lets the handler issue the asking phone a new one.

## What a response never carries

- **Secrets twice.** The two-step secret appears in `POST /me/two-factor` and recovery codes in the
  confirmation and `POST /me/recovery-codes`, once each. `GET /me/security` says only whether
  two-step is on, whether a setup is waiting and how many recovery codes are left. Tests check the
  secret and a recovery code are absent from it.
- **Other fans' emails.** Only `GET /me`, `GET /me/setup` and `PUT /me/email` carry an address, and it's
  the asking fan's own. Profiles, watchlists and cards carry none.
- **Whether an email has an account.** Joining, asking for a new joining code, finishing joining
  with a wrong code, asking for a reset link and changing an email all give the same answer and the
  same status for any address. Timing is close, not identical. Joining hashes the password and
  sends one email on both paths. A reset request for a real account writes a reset token before
  queueing its email, which an unknown address skips.
- **Tokens.** Device lists show the name and when it was last used; the token itself left the
  server once, when it was issued.

## The endpoints this chapter added

| Method and path | Token | Returns |
|---|---|---|
| `POST /accounts` | none | `202` `{ message }`, the same for any email; no token |
| `POST /accounts/verification` | none | `{ token (setup), user, setup }`, or `422` on `code` |
| `POST /accounts/verification/resend` | none | `202` `{ message }`, the same for any email |
| `POST /password-reset-links` | none | `202` `{ message }`, the same for any email |
| `POST /password-resets` | none | `{ message }`; every browser and phone signed out |
| `GET /me/setup` | setup | `{ setup, email, pending_email, genres }` |
| `POST /me/verification` | setup | `{ setup, email, token }` (`token` is new only when it trades a setup token for a full one) |
| `POST /me/verification/resend` | setup | `202` `{ message }` |
| `POST /me/onboarding/profile` | setup | `{ profile }` |
| `PUT /me/onboarding/interests` | setup | `{ user, setup, token }` (the full token) |
| `GET /users/{handle}/watchlist` | full | `{ data: [{ series, status, progress, score }], next }` |
| `GET /users/{handle}/card` | full | `{ card }` |
| `POST /me/profile` | full | `{ profile }` |
| `PUT /me/email` | full | `{ email, pending_email, setup }` |
| `PUT /me/password` | full | `{ token }`, or `409` while the same change runs |
| `GET /me/security` | full | `{ two_factor, recovery_codes_left, setup_pending, devices, browsers }` |
| `POST /me/two-factor` | full | `201` `{ secret, otpauth_url, qr_svg }` |
| `DELETE /me/two-factor` | full | `204` |
| `POST /me/two-factor/confirmation` | full | `{ recovery_codes }` |
| `POST /me/recovery-codes` | full | `{ recovery_codes }` |
| `DELETE /me/devices/{id}` | full | `204`, or `404` when it isn't the fan's |
| `DELETE /me/browser-sessions` | full | `204` |

`DELETE /tokens/current` moved into the setup group, so a setup token can sign its own phone out.

A password reset finishes with the token from the emailed link, which opens `/reset/{token}` on the
website. The app can register that path as a universal link (an Android App Link) and send the
token to `POST /password-resets` itself, or let the fan finish on the website.

## Edge cases and fallbacks

The answers to [rulebook](rulebook.md) section 3 for these endpoints that aren't obvious from the code:

| Ask | Answer |
|---|---|
| Unverified? | No token at all. Sign-in answers `403` and sends a new code; the website keeps the session but sends every page to `/verify` |
| Suspended or banned? | Their tokens answer `401`, setup tokens too; finishing joining refuses them like sign-in does. A banned fan's watchlist and card are `404` |
| Blocked? | A watchlist or card across a block, either way, is `404`, the same as a fan who doesn't exist (`blocks::refuse_if_hidden`) |
| Same request twice? | Joining twice with one address: the second is a taken address, so its owner gets a notice. Two right codes: the first verifies, the second is `422` (the code is gone). Two-step confirm, new recovery codes and a password change: a lock lets one run and the other gets `409`, so neither shows dead codes or a revoked token. Two `upgrade`s: delete-first, so only one gets a full token |
| End of a list, or the cursor row deleted? | The watchlist cursor is a position, not a row id, so a deleted line doesn't break it; `next` is `null` at the end; a cursor that doesn't parse starts from the top |
| Long or unusual input? | Name 60, handle 3–30 of `[a-z0-9_.]`, email 255, device name 100; names and bios take CJK, emoji and right-to-left text and are escaped in mail templates |
| Mail provider down? | Joining still answers `202` and logs the failure; the code can be sent again. A failing email-change notice fails the request before anything is signed out |
| Rate limited? | `429` with `Retry-After` from every bucket; the per-account code caps answer as if a code was sent |
| Token expired in the app? | `401`; the app goes back to sign-in |
| Old app, new API? | Joining changed before any app shipped: `POST /accounts` no longer returns a token. From here on, v1 only grows |
| Owner decision pending? | See the roadmap row: setup tokens last 24 hours; resets finish by the emailed link |

## Tests

[`tests/api_accounts.rs`](../tests/api_accounts.rs) and [`tests/api_settings.rs`](../tests/api_settings.rs)
cover every endpoint above. A few are worth reading for the technique:

- **Real tokens, not `acting_as`.** `acting_as` skips the request guard, so it can't prove a setup
  token is refused. The scope tests issue real tokens with `tokens::issue` and send them with
  `.token(…)`; `every_settings_endpoint_needs_a_full_token` sends each settings route with no token
  and with a setup token and expects `401` from all of them.
- **The whole join, end to end:** sign up (no token), a wrong code and an unknown address answering
  alike, the right code (read from the faked `VerificationCode` mail) for a setup token, the
  interests, then proof that the setup token is dead and the new one works.
- **No answer tells addresses apart:** joining with a taken address, asking for a new code and the
  reset request each compare the two JSON bodies for equality.
- **A code proves one address:** `a_code_sent_to_one_address_never_verifies_another` points the row
  at another address after the code went out and checks the code moves the account nowhere.
- **Paging without repeats:** `a_watchlist_pages_by_cursor_without_repeating_a_line` walks five
  lines two at a time and checks every line appears exactly once.
- **Limits are real:** one two-step test was split in two because seven account changes in a row
  hit the six-a-minute bucket. The limit applies to tests as it does to scripts.
