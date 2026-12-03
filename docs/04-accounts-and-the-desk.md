# Accounts, profiles and The Desk

Milestone 1 builds everything around a person: joining, logging in, two-step sign-in, a profile,
following, settings, mobile sign-in tokens, and The Desk, where staff look people up and act on
their accounts. Laravel for Rust ships the building blocks (sessions, password resets, rate
limiting, policies) but no starter kit, so every page here is written by hand.

## Joining takes three steps

1. **`/join`** ([`registration.rs`](../src/http/handlers/auth/registration.rs)) creates the account with
   a name, a handle, an email and a password, logs the person in, and emails a six-digit code.
2. **`/verify`** ([`email_verification.rs`](../src/http/handlers/auth/email_verification.rs)) checks the
   code. Codes instead of links mean the same flow works in the mobile app, where opening a link
   would leave the app.
3. **`/welcome`** asks for a photo, a cover, a bio and up to twelve interests.

The [`onboarded`](../src/http/middleware/mod.rs) middleware sends anyone who skipped a step back to it.

### The verification code

[`actions/verification.rs`](../src/actions/verification.rs) keeps only a SHA-256 hash of the code in the
cache, for 15 minutes. A code works once, sending a new one replaces the old one, and both routes
are throttled, so nobody can flood an inbox or guess a million codes.

```rust
let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);
cache::put(&key(user), hash(&code), 15.minutes()).await?;
```

A v4 UUID carries 122 random bits from the operating system, more than enough for six digits.

### Local email goes to Mailpit

Laravel for Rust has no SMTP transport, but it does let you write one.
[`support/mailpit.rs`](../src/support/mailpit.rs) is a mail transport about 40 lines long that posts
each email to [Mailpit](https://mailpit.axllent.org)'s HTTP API. Run `brew services start mailpit`,
set `MAIL_MAILER=mailpit`, and read every email at <http://127.0.0.1:8025>. Production uses the
built-in Resend mailer instead.

## Logging in

[`sessions.rs`](../src/http/handlers/auth/sessions.rs) follows the framework's pattern: rate-limit by
email and IP, count only failures, and clear the counter on success. Two extra rules:

- Banned and suspended people get a clear message instead of a session. The
  [`account_guard`](../src/http/middleware/mod.rs) middleware also signs out anyone banned
  mid-session, on their next request.
- With two-step sign-in on, a correct password only parks the person's id in the session and sends
  them to `/login/two-step`. They are logged in only after the authenticator code, or a recovery
  code, checks out.

## Two-step sign-in without a service

[`actions/two_factor.rs`](../src/actions/two_factor.rs) implements standard authenticator codes (TOTP,
RFC 6238) with the `totp-rs` crate, and draws the setup QR code as an inline SVG with the `qrcode`
crate, so no secret ever leaves the server as an image request.

- The secret is stored with `Encrypted<String>`: the database only ever sees ciphertext.
- Setup is two-phase. The new secret waits on the server, encrypted, for fifteen minutes until the
  person proves their app produces the right code; only then is it saved. It waits in the cache
  rather than the session so the app's Settings run the same steps ([chapter 24](24-the-api.md)).
- Eight recovery codes are shown once, stored encrypted, and each works exactly once.

## Profiles and follows

`/@handle` binds the user by handle with `route.get("/@{user:handle}", profiles::show)`, so the
handler receives a `User` and an unknown handle is a 404 before any code runs.

[`actions/follows.rs`](../src/actions/follows.rs) keeps `followers_count` and `following_count` on the
`users` row and changes them in the same transaction as the `follows` row. That keeps the
counters exact while profile pages never have to count a million rows. Following twice, or
yourself, does nothing (`ON CONFLICT DO NOTHING` and a `CHECK` constraint).

Follower lists use keyset pagination: the "Older" link carries the last row's follow time and id,
so page 1,000 costs the same as page 1.

## Photos are re-encoded in Rust

[`actions/avatars.rs`](../src/actions/avatars.rs) decodes every upload with the `image` crate, crops it
to fill (512×512 for photos, 1500×500 for covers) and stores a fresh JPEG. Re-encoding does three
jobs at once: it resizes, it strips camera metadata such as GPS location, and it rejects any file
that only claims to be an image. The work runs on `laravel::task::spawn_blocking` so it never
stalls the async server.

## Mobile sign-in tokens

The mobile app trades an email and password (plus the two-step code when it's on) for a token at
`POST /api/v1/tokens`. [`actions/tokens.rs`](../src/actions/tokens.rs) stores only the token's SHA-256
hash, and [`services/api_tokens.rs`](../src/services/api_tokens.rs) is a `RequestGuard` that looks the hash up on each
request. A leaked database therefore never hands out working tokens.

The API has no session, so the login check can't use the session guard. It checks the password
itself, and when no account matches it still checks a decoy bcrypt hash, so the response time
doesn't reveal which emails have accounts.

## The Desk

The Desk lives at `/desk`. Six roles come with every install (owner, admin, moderator, support,
catalogue editor, analyst), each granting named permissions such as `people.moderate`.

- [`DeskPolicy`](../src/models/role.rs) is an async policy: every ability looks the person's
  permissions up, and `view` answers **404**, not 403, so The Desk's existence isn't confirmed to
  anyone without access.
- People search stays fast over a million accounts. Name and handle match through trigram indexes
  (`pg_trgm`), email matches exactly through the lowercase-email index, and results page by
  `(created_at, id)`.
- In production, staff must turn on two-step sign-in before The Desk opens.

### An audit log the app can't rewrite

Every staff action calls [`actions::audit::record`](../src/actions/audit.rs). The migration that creates
`audit_logs` also revokes `UPDATE`, `DELETE` and `TRUNCATE` on it from `koma_app`, the role the
running app uses. Even a bug, or an attacker inside the app, can add entries but can't change or
remove them:

```sql
REVOKE UPDATE, DELETE, TRUNCATE ON audit_logs FROM koma_app;
```

## Try it

```bash
scripts/db.sh migrate && scripts/db.sh koma:seed
```

| Account | Password | Role |
|---|---|---|
| `demo@koma.test` | `password` | owner |
| `admin@koma.test`, `moderator@koma.test`, `support@koma.test`, `catalogue@koma.test`, `analyst@koma.test` | `password` | one role each |

These are seeded test accounts for your own machine only.
