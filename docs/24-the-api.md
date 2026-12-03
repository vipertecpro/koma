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

There are two ways in, and both return the same shape:

```http
POST /api/v1/tokens        { email, password, device_name, code? }
POST /api/v1/accounts      { name, handle, email, password, password_confirmation, device_name }

→ { "token": "koma_…", "user": { … }, "setup": { "step": "verify" | "welcome" | "done", … } }
```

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
| `setup` | any other account | `GET /me/setup`, `POST /me/verification`, `…/resend`, the two welcome steps | 24 hours from issue, never moved on |

`tokens::issue` picks the scope from the account, so no caller can hand a full token to an account
that hasn't verified its email. Two request guards read the scope
([`src/services/api_tokens.rs`](../src/services/api_tokens.rs)). The everyday one finds, checks and
extends a token in one statement:

```sql
UPDATE api_tokens SET last_used_at = now(), expires_at = now() + interval '90 days'
WHERE token_hash = $1 AND expires_at > now() AND scope = 'full'
RETURNING user_id
```

and then also refuses a suspended or banned fan, or an account that has stopped being set up (it
changed its email and hasn't verified the new one). The setup guard takes either scope from any
active account, so a fan who changed their email can verify the new address from the phone they're
already signed in on. It extends only full tokens:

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

Changing the password from the app (`PUT /me/password`) revokes every token, the asking phone's
included, then issues that phone a fresh one in the answer. The app swaps it in; every other
phone, an attacker's included, is out.

## Errors

The API always answers in JSON, and the status says what kind of problem it is:

| Status | Meaning | The app's move |
|---|---|---|
| `401` | No token, an expired or revoked one, or a setup token on a full endpoint | Sign in again, or finish setup |
| `404` | Not found, **or not yours to see**: another fan's device, a banned fan's watchlist | Show "not found" |
| `409` | The request doesn't fit the account's state: two-step is already on, no setup is waiting | Refresh `GET /me/security` |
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
| `verify` | 6 a minute per fan | `/verify`, `POST /me/verification` |
| `verify-resend` | 3 a minute per fan | `/verify/resend`, `POST /me/verification/resend` |
| `forgot` | 4 a minute per address | `/forgot`, `POST /password-reset-links` |
| `password-resets` | 6 a minute per address | `/reset`, `POST /password-resets` |
| `profile-changes` | 10 a minute, 60 an hour | `/welcome/*`, `/settings/profile`, `POST /me/onboarding/*`, `POST /me/profile` |
| `account-changes` | 6 a minute, 30 an hour | email, password, two-step, recovery codes, devices, browsers |
| `api` | 120 a minute | every token request, as a backstop |

A throttle refills, so it can't be the only defence for a secret with a million values. The
verification code also counts wrong guesses per code
([`src/actions/verification.rs`](../src/actions/verification.rs)): after five, the code is deleted
and only a new one works. The count uses `cache::increment_or_add`, which is atomic, so guesses
sent in parallel can't share one count. Two-step codes have the per-account daily limit from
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
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
    #[validate(required, current_password)]
    pub password: Password,
}
```

`current_password` and `ignore = user` read the signed-in fan from the session on the website and
from the request guard on the API, so the same struct validates both. The website handler
([`settings/email.rs`](../src/http/handlers/settings/email.rs)) and the API handler
([`api/settings/email.rs`](../src/http/handlers/api/settings/email.rs)) each call
`accounts::change_email` and differ only in what they send back.

Where the website kept state in its session, the state moved to the server so both clients can use
it. Two-step setup used to park the new secret in the browser session until the first code came
back. The app has no session, so the secret now waits in the cache, encrypted with
`crypt::encrypt_string`, for fifteen minutes ([`actions::two_factor::begin_setup`](../src/actions/two_factor.rs)),
and both Settings pages confirm it through `confirm_setup`.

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
- **Whether an email has an account.** `POST /password-reset-links` gives the same answer and the
  same status for any address, and the reset email is queued, so the time taken doesn't differ
  either. Joining is the one place that does say an email is taken, as `/join` does, behind the
  `join` throttle.
- **Tokens.** Device lists show the name and when it was last used; the token itself left the
  server once, when it was issued.

## The endpoints this chapter added

| Method and path | Token | Returns |
|---|---|---|
| `POST /accounts` | none | `201` `{ token (setup), user, setup }` |
| `POST /password-reset-links` | none | `202` `{ message }`, the same for any email |
| `POST /password-resets` | none | `{ message }`; every browser and phone signed out |
| `GET /me/setup` | setup | `{ setup, email, genres }` |
| `POST /me/verification` | setup | `{ setup, token }` (`token` is new only when setup just finished) |
| `POST /me/verification/resend` | setup | `202` `{ message }` |
| `POST /me/onboarding/profile` | setup | `{ profile }` |
| `PUT /me/onboarding/interests` | setup | `{ user, setup, token }` (the full token) |
| `GET /users/{handle}/watchlist` | full | `{ data: [{ series, status, progress, score }], next }` |
| `GET /users/{handle}/card` | full | `{ card }` |
| `POST /me/profile` | full | `{ profile }` |
| `PUT /me/email` | full | `{ email, setup }` |
| `PUT /me/password` | full | `{ token }` |
| `GET /me/security` | full | `{ two_factor, recovery_codes_left, setup_pending, devices, browsers }` |
| `POST /me/two-factor` | full | `201` `{ secret, otpauth_url, qr_svg }` |
| `DELETE /me/two-factor` | full | `204` |
| `POST /me/two-factor/confirmation` | full | `{ recovery_codes }` |
| `POST /me/recovery-codes` | full | `{ recovery_codes }` |
| `DELETE /me/devices/{id}` | full | `204`, or `404` when it isn't the fan's |
| `DELETE /me/browser-sessions` | full | `204` |

A password reset finishes with the token from the emailed link, which opens `/reset/{token}` on the
website. The app can register that path as a universal link (an Android App Link) and send the
token to `POST /password-resets` itself, or let the fan finish on the website.

## Tests

[`tests/api_accounts.rs`](../tests/api_accounts.rs) and [`tests/api_settings.rs`](../tests/api_settings.rs)
cover every endpoint above. A few are worth reading for the technique:

- **Real tokens, not `acting_as`.** `acting_as` skips the request guard, so it can't prove a setup
  token is refused. The scope tests issue real tokens with `tokens::issue` and send them with
  `.token(…)`; `every_settings_endpoint_needs_a_full_token` sends each settings route with no token
  and with a setup token and expects `401` from all of them.
- **The whole join, end to end:** sign up, a wrong code, the right code (read from the faked
  `VerificationCode` mail), the interests, then proof that the setup token is dead and the new one
  works.
- **Paging without repeats:** `a_watchlist_pages_by_cursor_without_repeating_a_line` walks five
  lines two at a time and checks every line appears exactly once.
- **Limits are real:** one two-step test was split in two because seven account changes in a row
  hit the six-a-minute bucket. The limit applies to tests as it does to scripts.
