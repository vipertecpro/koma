# Learning chapters

Read them in order, or jump to what you need. Each chapter points at the exact files it explains.

| Chapter | |
|---|---|
| [The rulebook](rulebook.md) | The rules every change follows: security first, edge cases, code, dependencies, Fable's review gates |
| [The roadmap](roadmap.md) | Everything a finished Koma contains, where each piece stands, owner decisions and holds |
| [00 The plan](00-plan.md) | Research, concept, every page, architecture and build order |
| [01 Laravel for Rust, for Laravel developers](01-laravel-for-rust-for-laravel-developers.md) | The map from Laravel PHP, and what differs |
| [02 Database roles and seeding at scale](02-database-roles-and-seeding.md) | Three least-privilege roles, and a million rows in seconds with COPY |
| [03 A design system without a UI kit](03-design-system.md) | Tokens shared by both apps, a colour per series, layered component CSS, fonts, native UX on each platform |
| [04 Accounts, profiles and The Desk](04-accounts-and-the-desk.md) | Codes, two-step sign-in, follows, tokens, roles, an audit log the app can't rewrite |
| [05 Series, the watchlist and the spoiler shield](05-series-and-the-spoiler-shield.md) | Exact counters with one upsert, an index per filter, a rule tested on its own |
| [06 A real catalogue from open data](06-real-catalogue-and-characters.md) | Choosing sources by licence, linking art instead of copying it, Wikidata in four small queries |
| [07 推し, birthdays and pilgrimage](07-oshi-birthdays-and-pilgrimage.md) | One 推し with exact counts, birthdays on Japan time, a stamp book that never learns where you are, reminders without a push server |
| [08 Hardening](08-hardening.md) | Tokens that end, two-step codes that work once, a limit on every write, staff rank, a Content Security Policy with a nonce |
| [09 Posts](09-posts.md) | Spoilers that never leave the server, pictures redrawn without their GPS, keyset feeds, delete versus remove, previews that can't spoil |
| [10 Comments and replies](10-comments-and-replies.md) | A conversation deferred behind the post, threads two levels deep, spoiler comments that follow the post's shield, counts that never drift |
| [11 Browse](11-browse.md) | One page with seven ways in, generated columns for A to Z, a statement per list instead of `OR`, a disclosure menu and a filter sheet built on `<dialog>` |
| [12 The home feed](12-home-feed.md) | Pull instead of fan-out, one statement in three branches, partial indexes a cached plan can prove, a check that must sit before the `LIMIT`, a stricter shield for posts that come to you, infinite scroll that stays accessible |
| [13 Reactions, saved posts and hashtags](13-reactions-saved-and-hashtags.md) | One upsert that reports what it replaced, counts locked in a fixed order, a saved list keyed by the save, a tag rule written twice and tested once, hiding without confirming |
| [14 Notifications](14-notifications.md) | One row per group, one upsert that opens or bumps it, a partial unique index that starts a new group once read, visibility applied when read so a restore brings things back, a capped unread count, mentions read the same way twice |
| [15 Search, explore and previews](15-search-and-explore.md) | Trigrams and full text side by side, a typo threshold set for one transaction, expression indexes the query must repeat exactly, ranking by relevance with a capped `OFFSET`, a five-minute Explore, hover cards that work by keyboard and touch |
| [16 Blocking, muting and reports](16-blocking-and-reports.md) | One rule for who sees whose things in one file, an array parameter that keeps one statement text, a lock that stops a follow racing a block |
| [17 The Proof desk](17-the-proof-desk.md) | A decision, its outcome and its audit entry in one transaction, `FOR UPDATE` settling two moderators at once, staff rank, keyboard triage, word and link rules that refuse or hold |
| [18 Friends and clubs](18-friends-and-clubs.md) | Friends that need no table, suggestions that sample before they count, clubs whose private posts no reader can reach |
| [19 Pages and verification](19-pages-and-verification.md) | Posting as a studio without giving yourself away, a team limit the database keeps, and a badge that can't move to a new name |
| [20 Events](20-events.md) | Times that keep their zone, a capacity the database settles, an address only people going can read, and reminders the phone schedules itself |
| [22 Realtime: a Pusher client of our own](22-realtime.md) | The Pusher protocol in one screen, a client in 300 lines with backoff and heartbeat, one private channel per fan, why signals never carry bodies |
| [23 Messages: conversations, requests and groups](23-messages.md) | Requests from strangers, groups of 32, disappearing messages and their sweep, read receipts that are mutual, catching up by cursor without a socket, what encryption at rest does and doesn't protect, The Desk's metadata-only view |
| [24 The API](24-the-api.md) | One contract for two products: token scopes and lifetimes, versioning, errors, rate limits shared with the website, keyset cursors, one action behind every endpoint |
| [Benchmarks](../benchmarks/README.md) | How to measure honestly, and the latest results |
| [Security](../security/README.md) | What each scanner checks, and the latest reports |
| [The website, the API and the app](parity.md) | Two products joined by `/api/v1`, and the table that keeps every feature in step |
| [Mobile](https://github.com/vipertecpro/koma-mobile#readme) | The NativePHP app, built from native screens that talk to the API |

New chapters arrive with each milestone.
