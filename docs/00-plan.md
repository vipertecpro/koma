# The plan

This is the plan Koma is built from, agreed before any code was written (2 December 2026). It records
what was researched, what the product is, every page, the architecture and the order of work.

## Research

Pinterest and Dribbble searches for anime social apps, manga-style UI, anime community apps and
manga readers turned up three patterns to avoid and a few lessons to keep.

**Avoid**

- A famous character cut out over a big title. Most anime UIs lean on copyrighted characters for
  their look; without the character there's no design left, and a public repo can't ship them.
- Streaming-catalogue clones: dark screens, red accents, poster grids.
- Pastel kawaii with purple-pink gradients, the most common "anime app" template.

**Keep**

- One committed metaphor carries a design (seen in "Love Crime" by Xmethod, a dating app styled
  entirely as a case file).
- The craft of manga is enough identity: ink linework, screentone, huge lettering ("Kotoro Nigashi"
  by PerryPixel; "Beyond the Ordinary", laid out as manga panels).
- Energy comes from lettering and print texture, not gradients ("Futuro Fashion", "Rad Comic").
- A refined serif next to dot-matrix numerals gives numbers character ("TRACE" by Yana).

## Concept: a manga we all draw together

Koma (コマ) is the Japanese word for a manga panel. The product is built from how manga is made.
Navigation labels stay plain; the manga language lives in visuals, motion and microcopy.

| Feature | Label | Treatment |
|---|---|---|
| Feed posts | Home | Posts are panels on a page; big moments get a splash panel |
| Reactions | Reactions | Sound effects fans use: ドキドキ, 尊い, ワクワク, ｗｗｗ, ぐすん, ゴゴゴ |
| Spoilers | Spoiler shield | Screentone and ネタバレ注意 tape until your watchlist says you've seen the episode |
| Chats | Messages | Speech balloons; all caps becomes a shout burst, disappearing messages are dashed whispers |
| Stories | Stories | Four-panel yonkoma strips |
| Reels | Reels | The scrubber is an animator's timesheet |
| Profile | Profile | A volume cover: name in heavy gothic, "VOL. 03" for years on Koma |
| Clubs | Clubs | School club rooms with a president, members and a notice board |
| Going live | Live | Focus lines burst around "On air" |
| Admin | The Desk | The editorial office; moderation happens at the proof desk with a red pen |

## Design system

Light-first, because manga lives on paper; dark mode is inking at night. Black ink plus spot inks,
the way doujinshi are printed: fluorescent pink for the brand, highlighter yellow for what's new,
red pen for live and destructive actions. Shading is always screentone dots. Five OFL fonts with
Japanese support: Dela Gothic One, Rampart One, Zen Kaku Gothic New, Yusei Magic, DotGothic16. Motion
uses browser features only. See [03-design-system.md](03-design-system.md).

## Customer pages (53)

| ID | Page | Route |
|---|---|---|
| C01 | Landing | `/` |
| C02 | Sign up (account, handle, photo, favourite series) | `/join` |
| C03 | Log in | `/login` |
| C04 | Verify email (six-digit code) | `/verify` |
| C05 | Two-step check | `/login/two-step` |
| C06 | Reset password | `/forgot`, `/reset/{token}` |
| C07 | Public profile and post | `/@handle`, `/p/{id}` |
| C08 | Legal and guidelines | `/terms`, `/privacy`, `/guidelines` |
| C09 | Home feed | `/home` |
| C10 | Composer (credits, series and episode tag, spoiler switch) | `/create` |
| C11 | Post | `/p/{id}` |
| C12 | Saved | `/saved` |
| C13 | Series | `/series/{slug}` |
| C14 | Episode discussion | `/series/{slug}/ep/{n}` |
| C15 | Watchlist | `/@handle/watchlist` |
| C16 | Reels | `/reels` |
| C17 | Reel studio | `/reels/new` |
| C18 | Stories | `/stories/{handle}` |
| C19 | Live now | `/live` |
| C20 | Live stream | `/live/{id}` |
| C21 | Go live | `/live/new` |
| C22 | Profile | `/@handle` |
| C23 | Gallery | `/@handle/gallery` |
| C24 | Album | `/@handle/albums/{id}` |
| C25 | Friends | `/friends` |
| C26 | Edit profile | `/settings/profile` |
| C27 | Messages | `/messages` |
| C28 | Conversation | `/messages/{id}` |
| C29 | New group | `/messages/new` |
| C30 | Group settings | `/messages/{id}/settings` |
| C31 | Call | `/calls/{id}` |
| C32 | Incoming call | overlay |
| C33 | Clubs | `/clubs` |
| C34 | Club | `/clubs/{slug}` |
| C35 | Start a club | `/clubs/new` |
| C36 | Run a club | `/clubs/{slug}/manage` |
| C37 | Page | `/pages/{slug}` |
| C38 | Create a page | `/pages/new` |
| C39 | Manage page | `/pages/{slug}/manage` |
| C40 | Events | `/events` |
| C41 | Event | `/events/{id}` |
| C42 | Create an event | `/events/new` |
| C43 | Market | `/market` |
| C44 | Listing | `/market/{id}` |
| C45 | Sell | `/market/sell` |
| C46 | My listings and offers (no in-app payments in v1) | `/market/mine` |
| C47 | Explore | `/explore` |
| C48 | Search (English and Japanese) | `/search?q=` |
| C49 | Hashtag | `/tags/{tag}` |
| C50 | Notifications | `/notifications` |
| C51 | Settings (incl. spoiler shield strength) | `/settings/*` |
| C52 | Report | modal |
| C53 | Error and maintenance pages | 403, 404, 419, 429, 500, 503 |

## The Desk: admin pages (25)

| ID | Page | Route |
|---|---|---|
| A01 | Overview (live numbers) | `/desk` |
| A02 | Analytics (charts in plain SVG) | `/desk/analytics` |
| A03 | System | `/desk/system` |
| A04 | People | `/desk/users` |
| A05 | Person | `/desk/users/{id}` |
| A06 | Roles and permissions | `/desk/roles` |
| A07 | Staff account (two-step required) | `/desk/account` |
| A08 | Audit log (append-only) | `/desk/audit` |
| A09 | Content | `/desk/content` |
| A10 | Proof desk (moderation queue, keyboard triage) | `/desk/proofs` |
| A11 | Appeals | `/desk/appeals` |
| A12 | Rules (words, links, media hashes, repost detection, spoiler keywords) | `/desk/rules` |
| A13 | Conversations (metadata only unless reported) | `/desk/conversations` |
| A14 | Tags and trends | `/desk/tags` |
| A15 | Live and calls | `/desk/live` |
| A16 | Clubs | `/desk/clubs` |
| A17 | Pages and verification | `/desk/pages` |
| A18 | Events | `/desk/events` |
| A19 | Market (prohibited items, counterfeit and scam reports) | `/desk/market` |
| A20 | Series catalogue | `/desk/catalogue` |
| A21 | Configuration | `/desk/config` |
| A22 | Feature flags | `/desk/flags` |
| A23 | Announcements | `/desk/announcements` |
| A24 | Media pipeline | `/desk/media` |
| A25 | Bench room (benchmark and scan results) | `/desk/bench` |

## Architecture

- **One Laravel for Rust binary** serves the React pages (Inertia, SSR later), The Desk, the mobile
  API at `/api/v1` and, from M4, Reverb WebSockets. PostgreSQL 18 holds everything; Redis arrives
  for cache, queues and presence when the features need it.
- **A second, small Rust binary, the media server** (`crates/media/`, M5 and M7), built on the
  `str0m` WebRTC library: group calls (one-to-one calls go browser to browser) and live ingest over
  WHIP from browsers or OBS. ffmpeg turns live streams into one-second HLS segments (3 to 6 seconds
  of delay). Safari, iOS and Chrome 142+ play HLS natively; for the rest we write a small Media
  Source Extensions player instead of using a library.
- **Signalling**: Reverb carries ringing, presence and mute state. Call setup details go over HTTPS
  because Reverb caps a message at 10 KB.
- **Hosting is decided later.** The media server and TURN need UDP and a public IP, which Laravel
  Cloud doesn't offer, and managed Reverb's quotas wouldn't hold a busy live chat.

## Mobile, in parallel

> **Changed on 3 December 2026.** The app is now a separate product built from native SuperNative
> screens (NativePHP Mobile v4), with no React, Inertia or web view. It shares only `/api/v1` and
> the brand file with the website. See [the rulebook](rulebook.md) and [`parity.md`](parity.md).
> The original plan follows.

NativePHP 4.9 with Inertia + React screens sharing `@koma/ui`. Laravel on the phone calls
`/api/v1` server-to-server. Known limits: Android's web view denies camera and microphone until a
small native plugin grants them (written in M5), there's no native call screen (incoming calls
arrive as push notifications), and sockets and capture only run while the app is open.

## Data

Two seed profiles: `dev` for everyday work and `showcase` for benchmarks, about 210 million rows by
M11. Seeding is deterministic from a fixed seed and every piece of media is generated.

## Build order

Each milestone ships the feature, its Desk pages, its mobile screens, full-size seed data,
benchmarks and a docs chapter.

M0 Foundations · M1 Accounts and profiles · M2 Series, watchlist, spoiler shield · M3 Posts and feed ·
M4 Messages · M5 Calls · M6 Reels, stories, media · M7 Live streaming · M8 Clubs and pages ·
M9 Events and market · M10 Discovery and control · M11 Launch.

## Decisions

- **No kits.** No Filament, no UI kits, no animation, chart or player libraries, no pusher-js. Small
  single-purpose libraries (image codecs, authenticator codes, SMTP, TypeScript type export, the
  `str0m` WebRTC engine) and the ffmpeg binary are allowed.
- **PostgreSQL**, the framework's first-class database.
- **Invented content only.** No real characters, logos or artwork anywhere. Watch parties sync play
  state while each viewer uses their own legal stream; Koma never rebroadcasts episodes.
- **A small Laravel for PHP twin** in `benchmarks/php-baseline/` (M11) serves the same read endpoints
  from the same database, for a fair comparison.
