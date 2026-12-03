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
| Sign in, with two-step | `/login`, `/login/two-step` | `POST /tokens` (takes `code`; answers `setup`, or `403` when unverified), `DELETE /tokens/current` | Login; a `setup` token continues to the welcome steps, and a `403` opens the code screen | ✓ |
| Sign up | `/join`, `/join/verify` | `POST /accounts`, `POST /accounts/verification`, `…/resend` | Join, JoinVerify | ✓ |
| Verify email | `/verify` | `GET /me/setup`, `POST /me/verification`, `…/resend` | Welcome (verify); Settings → Email verifies a changed address | ✓ |
| Reset password | `/forgot`, `/reset/{token}` | `POST /password-reset-links`, `POST /password-resets` | ForgotPassword, ResetPassword (the emailed link opens the website until the app claims `/reset/{token}`) | ✓ |
| Onboarding (handle, interests) | `/welcome`, `/welcome/interests` | `POST /me/onboarding/profile`, `PUT /me/onboarding/interests` | Welcome (profile, interests); the photo and cover the endpoint takes aren't sent from the app | ◐ photos in the app |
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
| A fan's watchlist | `/@handle/watchlist` | `GET /users/{handle}/watchlist` | Watchlist | ✓ |
| Fan card | `/@handle/card` | `GET /me/card`, `GET /users/{handle}/card` | Fan card (own), FanCard (others') | ✓ |
| Edit profile | `/settings/profile` | `POST /me/profile` | Settings → Profile; the photo and cover can be removed here but are chosen on the website | ◐ photos in the app |
| Email and password | `/settings/account` | `PUT /me/email`, `PUT /me/password` | Settings → Email, Password | ✓ |
| Two-step setup, browsers, devices | `/settings/security` | `GET /me/security`, `/me/two-factor`, `…/confirmation`, `/me/recovery-codes`, `DELETE /me/devices/{id}`, `DELETE /me/browser-sessions` | Settings → Security (two-step, recovery codes, phones, browsers) | ✓ |
| Inbox and message requests | `/messages` | `GET /conversations?folder=`, `GET /conversations/pulse` | Inbox (inbox and requests) | ✓ |
| Start a conversation or a group | `/messages/new` | `POST /conversations`, `GET /contacts` | NewMessage, NewGroup | ✓ |
| A conversation: read, send, typing, read position | `/messages/{id}` | `GET /conversations/{id}`, `POST …/messages`, `…/read`, `…/typing` | Conversation, with an outbox keyed by `client_id`; disappearing messages leave an open conversation when due; typing and "seen" aren't shown, and there's no report flag | ◐ typing, seen and report in the app |
| Accept or decline a request | `/messages/{id}` | `POST`/`DELETE /conversations/{id}/acceptance` | Conversation | ✓ |
| Group name, members, roles, disappearing messages | `/messages/{id}/settings` | `PUT /conversations/{id}`, `…/members`, `…/members/{handle}` | ConversationSettings (name, timer, members) | ✓ |
| Read receipts setting | `/messages` | `PUT /me/read-receipts` | Inbox | ✓ |
| Live updates | Socket, with polling as the fallback | `GET /realtime`, `POST /broadcasting/auth` | Polls the pulse (inbox 15 s, conversation 6 s, Home 30 s); a socket waits for a plugin | ◐ app |
| Unread badge | Header link | `GET /conversations/pulse` | Messages tab badge | ✓ |
| Home feed (track A) | `/home` | `GET /feed`, `GET /feed/new` | ✗ | ◐ app |
| Reactions, saved posts, hashtags (track A) | `/p/{id}`, `/saved`, `/tags/{tag}` | `POST`/`DELETE /posts/{post}/reaction`, `POST`/`DELETE /comments/{comment}/reaction`, `POST`/`DELETE /posts/{post}/save`, `GET /saved`, `GET /tags/{tag}` | ✗ | ◐ app |
| Notifications (track A) | `/notifications`, `/settings/notifications`, the bell in the header | `GET /notifications`, `GET /notifications/unread`, `POST /notifications/read`, `GET`/`PUT /notification-settings` | ✗ | ◐ app |
| Search, explore, previews (track A) | `/search`, `/explore`, quick search in the header, hover cards | `GET /search`, `GET /search/quick`, `GET /explore`, `GET /series/{slug}/preview`, `GET /characters/{slug}/preview` | ✗ | ◐ app |
| Block and mute (track B) | the profile's menu, `/settings/safety` | `POST`/`DELETE /users/{handle}/block`, `POST`/`DELETE /users/{handle}/mute`, `GET /me/blocks`, `GET /me/mutes` | ✗ | ◐ app |
| Report a post, comment, profile or message (track B) | the report sheet on each, `/settings/safety` | `GET /reports/reasons`, `POST /reports`, `GET /me/reports` | ✗ | ◐ app |
| Decisions about your own things (track B) | `/settings/safety` | `GET /me/decisions` | ✗ | ◐ app |
| Friends and people you might know (track C) | `/friends`, `/@handle/friends` | `GET /me/friends`, `GET /me/suggestions`, `GET /users/{handle}/friends` | ✗ | ◐ app |
| Clubs: public and private, roles, requests, notices, club posts (track C) | `/clubs`, `/clubs/new`, `/clubs/{slug}`, `/clubs/{slug}/manage` | `GET /clubs`, `GET /me/clubs`, `POST /clubs`, `GET`/`PUT /clubs/{slug}`, `…/posts`, `…/members`, `POST`/`DELETE …/membership`, `…/requests` (approve, decline), `PUT`/`DELETE …/members/{user}`, `POST`/`DELETE …/notices`, `POST …/owner`, `GET /posts/{post}/pictures/{position}` | ✗ | ◐ app |
| Pages and verification (track C) | `/pages`, `/pages/new`, `/pages/{slug}`, `/pages/{slug}/manage` | `GET /pages`, `GET /me/pages`, `POST /pages`, `GET`/`PUT /pages/{slug}`, `…/posts`, `PUT`/`DELETE …/follow`, `GET`/`POST`/`DELETE …/managers`, `POST …/owner`, `POST …/verification` | ✗ | ◐ app |
| Events, answers and reminders (track C) | `/events`, `/events/new`, `/events/{id}`, `/events/{id}/edit` | `GET /events`, `GET /me/events` (with reminder keys), `GET /me/event-hosts`, `POST /events`, `GET`/`PUT /events/{event}`, `…/going`, `POST …/cancellation`, `PUT`/`DELETE …/rsvp` | ✗ | ◐ app |
| Appearance | `/settings/appearance` | ✗ | Settings → Appearance says the app follows the phone's light, dark and reduced-motion settings (owner decision: appearance stays on the device) | ✓ on the device |
| App lock (biometrics) | not on the web | not needed | Settings | app only |

## Being built now (parallel tracks)

Each track builds the website pages and the API, and adds its rows here when it merges. The native
app rebuild (E) merged without screens for D's, F's, A's and B's endpoints; track G added D's and
F's. A's, B's and C's rows wait for native screens, and their app column stays ✗ until a native
screen calls them.

**The app now carries private messages without block, mute or report.** Since G, the app has the
inbox, conversations and groups, but no way to block or mute a fan, no report flag on a message
(the website has one), and no bell, so it never shows the `message` and `group_added`
notifications either. That is the gap that matters most before a store submission, and it is the
next app track: native screens for A's and B's areas, block, mute and report first.

| Track | Features |
|---|---|
| A | Home feed, reactions, saved posts, hashtags, notifications, search and explore, quick search, hover previews (merged) |
| B | Block and mute, reports, the Proof desk, rules (merged) |
| B2 | Appeals, legal pages, error pages, staff two-step on The Desk |
| C | Friends, clubs, pages and verification, events (merged) |
| C2 | Market |
| D | Realtime updates, direct messages, message requests, groups (merged) |
| E | The app rebuilt as SuperNative screens, with no JavaScript (merged) |
| F | API parity: accounts, settings, fans' watchlists and cards (merged) |
| G | Native app screens for the merged API: sign up, verify, reset, onboarding, settings, a fan's watchlist and card, messages (merged) |

## Conventions every endpoint follows

- Token sign-in (`Authorization: Bearer …`), one rate-limit bucket per write, and the same
  authorization and spoiler rules as the website: one action and one policy serve both.
- Lists are paged with keyset cursors, never offsets.
- The app learns about new things by asking cheaply ("anything new since this cursor?", unread
  counts) when it opens or comes back to the front. Live sockets in the app wait for a native plugin.
- Responses carry only what the screen shows: no email addresses, no other fans' private settings.
