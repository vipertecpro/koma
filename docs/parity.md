# The website, the API and the app, kept in step

Koma is two products joined by one contract:

- **koma** (this repository) is the server and the website: Laravel for Rust, PostgreSQL, and
  Inertia React pages.
- **[koma-mobile](https://github.com/vipertecpro/koma-mobile)** is the phone app: NativePHP for
  Mobile v4 with SuperNative screens (PHP and Blade rendered as SwiftUI and Jetpack Compose). It
  shares no front-end code with the website.
- **`/api/v1`** is the only thing they share at run time. The app signs in for a token
  (`POST /api/v1/tokens`) and does everything else through the API.
- **[`design/tokens.json`](../design/tokens.json)** is the only file they share: the brand's
  colours, fonts and radii. The look is the same on both; the experience is native to each
  ([chapter 03](03-design-system.md#one-brand-two-native-apps)).

The rule: **a feature is done when a fan can use it on the website and in the app.** The table below
lists every fan-facing feature with its website route, its API endpoints and its app screen. A new
feature adds its row when it's built, and nothing is released (deployed or sent to the stores) while
a row has a gap. The Desk is for staff and stays on the website.

✓ in step · ✗ missing · ◐ partly there

## Fan-facing features

| Feature | Website | API (`/api/v1`) | App | Status |
|---|---|---|---|---|
| Sign in, with two-step | `/login`, `/login/two-step` | `POST /tokens` (takes `code`; a setup token until the account is set up), `DELETE /tokens/current` | Login | ✓ |
| Sign up | `/join` | `POST /accounts` (returns a setup token) | ✗ | ◐ app screen |
| Verify email | `/verify` | `GET /me/setup`, `POST /me/verification`, `POST /me/verification/resend` | ✗ | ◐ app screen |
| Reset password | `/forgot`, `/reset/{token}` | `POST /password-reset-links`, `POST /password-resets` (the emailed link's token) | ✗ | ◐ app screen |
| Onboarding (handle, interests) | `/welcome`, `/welcome/interests` | `POST /me/onboarding/profile`, `PUT /me/onboarding/interests` (returns the full token) | ✗ | ◐ app screen |
| Home | `/home` | `GET /discover`, `GET /me/upcoming` | Home | ✓ |
| Browse series | `/series?sort=…&format=…` | `GET /series`, `GET /meta` (the menu) | Series | ✓ |
| Series page, watchlist, watched episodes | `/series/{slug}` | `GET /series/{slug}`, `PUT /series/{slug}/watchlist`, watched episodes | Series | ✓ |
| Episode discussion and spoiler shield | `/series/{slug}/ep/{n}` | `GET /series/{slug}/episodes/{n}/posts` | Episode | ✓ |
| Characters, 推し, birthday wishes | `/characters/{slug}` | `GET /characters/{slug}`, `PUT`/`DELETE …/oshi`, `POST …/wishes` | Character | ✓ |
| Pilgrimage stamps | on the character and series pages | `POST`/`DELETE /places/{place}/stamps` | Character | ✓ |
| Compose a post, with pictures | `/create` | `POST /posts` | Create | ✓ |
| Post, comments and replies | `/p/{id}` | `GET /posts/{post}`, comments and replies | Post | ✓ |
| Delete own post or comment | `/p/{id}` | `DELETE /posts/{post}`, `DELETE /comments/{comment}` | Post | ✓ |
| Profile and their posts | `/@handle` | `GET /users/{handle}`, `GET /users/{handle}/posts` | Profile | ✓ |
| Follow, followers, following | `/@handle/followers`, `/@handle/following` | `POST`/`DELETE /users/{handle}/follow`, followers, following | Connections | ✓ |
| A fan's watchlist | `/@handle/watchlist` | `GET /users/{handle}/watchlist` | ✗ | ◐ app screen |
| Fan card | `/@handle/card` | `GET /me/card`, `GET /users/{handle}/card` | Fan card (own) | ◐ others' cards in the app |
| Edit profile | `/settings/profile` | `GET /me`, `POST /me/profile` (multipart) | ✗ | ◐ app screen |
| Email and password | `/settings/account` | `PUT /me/email`, `PUT /me/password` (returns this phone's new token) | ✗ | ◐ app screen |
| Two-step setup, browsers, devices | `/settings/security` | `GET /me/security`, `POST`/`DELETE /me/two-factor`, `POST /me/two-factor/confirmation`, `POST /me/recovery-codes`, `DELETE /me/devices/{id}`, `DELETE /me/browser-sessions` | ✗ | ◐ app screen |
| Appearance | `/settings/appearance` | not needed: kept in the browser, nothing on the server | app follows the phone's light/dark | ✓ |
| App lock (biometrics) | not on the web | not needed | Settings | app only |

## Being built now (parallel tracks)

Each track builds the website pages and the API. The app screens follow from those endpoints in the
native app rebuild, and each track adds its rows here when it merges.

| Track | Features |
|---|---|
| A | Home feed, reactions, saved posts, hashtags, notifications, search and explore, quick search, hover previews |
| B | Block and mute, reports, appeals, legal pages, error pages |
| C | Friends, clubs, pages and verification, events, market |
| D | Realtime updates, direct messages, message requests, groups |
| E | The app rebuilt as SuperNative screens, with no JavaScript |

## Conventions every endpoint follows

- Token sign-in (`Authorization: Bearer …`), one rate-limit bucket per write, and the same
  authorization and spoiler rules as the website: one action and one policy serve both.
- An account that hasn't verified its email and finished the welcome steps holds only a setup
  token, which opens the setup endpoints and nothing else ([chapter 24](24-the-api.md)).
- Lists are paged with keyset cursors, never offsets.
- The app learns about new things by asking cheaply ("anything new since this cursor?", unread
  counts) when it opens or comes back to the front. Live sockets in the app wait for a native plugin.
- Responses carry only what the screen shows: no email addresses, no other fans' private settings.
