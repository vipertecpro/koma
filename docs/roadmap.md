# The roadmap: everything Koma needs, and where it stands

This is the one list of what a finished Koma contains. Page ids (C for fans, A for The Desk) come
from [the plan](00-plan.md). Each merge into main updates this file in the same commit, and so
does any owner decision, dependency hold or open Fable finding. Feature-by-feature parity between
the website, the API and the app is in [`parity.md`](parity.md); the rules are in
[`rulebook.md`](rulebook.md).

✓ done · ◐ partly · ⧗ being built · · not started

Last updated: 4 December 2026 (C merged: friends, clubs, pages and events; Koma stays local until there's funding for hosting).

## Built, on main

| Area | Pages | Website | API | App | Fable gates | Docs |
|---|---|---|---|---|---|---|
| Foundations: design system, seeding, benchmarks, scanners | C01 | ✓ | ✓ | n/a | Security pass | 02, 03 |
| Accounts, profiles, follows, settings | C02–C07, C22, C26, C51 · A04–A08 | ✓ | ✓ | ◐ | Security pass (ch. 08), Track ✓ (F) | 04, 08, 24 |
| Series, episodes, watchlist, spoiler shield | C13–C15 | ✓ | ✓ | ✓ | Security pass (ch. 08) | 05 |
| A real catalogue from open data | | ✓ | ✓ | ✓ | Security pass | 06 |
| 推し, birthdays, pilgrimage stamps, fan card | | ✓ | ✓ | ✓ | Security pass (ch. 08) | 07 |
| Posts and The Desk's content queue | C07, C10, C11 · A09 | ✓ | ✓ | ✓ | Track ✓ | 09 |
| Comments and replies | C11 | ✓ | ✓ | ✓ | Track ✓ | 10 |
| Browse | C13 | ✓ | ✓ | ✓ | Plan ✓, Track ✓ | 11 |
| One brand for both apps | | ✓ | n/a | ✓ | Track ✓, Merge ✓ (D-E-F) | 03 |
| D: realtime updates, messages, message requests, groups | C27–C30 · A13 | ✓ | ✓ | ◐ | Track ✓, Merge ✓ (D-E-F) | 22, 23 |
| E: the app rebuilt as native SuperNative screens, with the shared brand | every app screen | n/a | n/a | ✓ | Track ✓, Merge ✓ (D-E-F) | koma-mobile |
| F: the API for every website feature the app lacked: sign up, verify, reset, onboarding, a fan's watchlist, edit profile, email and password, two-step, browsers and devices, others' fan cards | | n/a | ✓ | ◐ | Track ✓, Merge ✓ (D-E-F) | 24 |
| A: home feed, reactions, saved posts, hashtags, notifications, search, explore, quick search, hover previews | C09, C12, C47–C50 | ✓ | ✓ | ✗ | Plan ✓, Track ✓, Merge pending (A-B) | 12–15 |
| B: block and mute, reports (posts, comments, profiles and messages), the Proof desk, word, site and spoiler rules | C52 · A10 | ✓ | ✓ | ✗ | Track ✓, Merge pending (A-B) | 16–17 |
| G: native app screens for D's and F's endpoints: join, verify, reset, onboarding, settings, a fan's watchlist and card, messages (polling `/conversations/pulse`) | | n/a | n/a | ✓ | Track ✓, Merge pending | koma-mobile (6d32b5b) |
| C: friends and people you might know | C34 | ✓ | ✓ | ✗ | Track ✓, Merge pending (C) | 18 |
| C: clubs, public and private, with roles, requests, notices and club posts | C35–C36 | ✓ | ✓ | ✗ | Track ✓, Merge pending (C) | 18 |
| C: pages and verification | C37–C39 · A17 | ✓ | ✓ | ✗ | Track ✓, Merge pending (C) | 19 |
| C: events, with answers, capacity and reminders | C40–C42 · A18 | ✓ | ✓ | ✗ | Track ✓, Merge pending (C) | 20 |

**App** follows [`parity.md`](parity.md): tracks E and G's native screens cover every row marked
✓. A row marked ◐ has its screens with a piece missing: the profile photo is still chosen on the
website, and a conversation shows no typing or "seen" and polls instead of holding a socket. A's,
B's and C's rows (✗) have their API but no native screens yet; they need a track of their own.

## Being built: the parallel tracks

**Paused on 4 December 2026 by the owner; resumes only when the owner says so.** Where each track
stopped:

- A, B (areas 1–4), C (friends, clubs, pages, events), D, E, F and G are merged on main, with CI
  passing in both repositories.
- B2 (appeals, legal and error pages, staff two-step) has not started.
- C2 (market) has not started. Track C's drafts for it were never committed.
- The app screens for A's, B's and C's areas have not started.
- First on resuming: the C merge gate's blockers P1 and P2, then P3–P12 (see "Open Fable findings").
- No track session is running, and nothing unfinished is on main.

Each track works in its own copy, ends with a Fable track review, and is merged by the coordinator,
who then runs the Fable merge gate.

| Track | Area | Pages | Fable gates | Docs |
|---|---|---|---|---|
| B2 | Appeals, legal pages, error pages, staff two-step on The Desk | C08, C52, C53 · A10, A11 | | 16–17 |
| C2 | Market | C43–C46 · A19 | | 21 |

**Merge notes.** Tracks B, C and D each made one koma-mobile commit of React screens (block and
mute, friends, realtime in the web view) before the switch to a native app reached them. Those
commits are not merged: track E's native app replaces the React one, and native screens for those
areas follow once their server side is on main (track G for D's messages). F, D and E are merged,
then A and B together, with their cross-track hooks wired in one commit at the merge (blocks in
A's lists and D's messages, message reports, message notifications, the bell's live count). C
merged on its own, because it changes the same shared files. At that merge, club and page posts
were kept out of A's lists (a private club's posts reach only its current members, and nothing
names a page's managers), C's markers for A, B and D were wired (the bell's `club`, `page` and
`event` lines, blocks in friends, members and events, live event counts), and SQL clock
comparisons were made to read UTC. Market carries over as C2.

## Still to build

| Wave | Area | Pages | Waits on |
|---|---|---|---|
| Media | Reels, the reel studio, stories, gallery, albums, the media pipeline | C16–C18, C23, C24 · A24 | |
| Calls | Voice and video calls, built and tested against local Reverb | C31, C32 · A15 | |
| Live | Live streams, built and tested against local Reverb | C19–C21 · A15 | |
| Watch | The watch page and watching together, with legal streams only | | The player engine, TMDB and YouTube keys |
| Catalogue | The weekly airing schedule, fan requests reviewed in The Desk, voice actors, series history | A20 | The AniList permission reply |
| The Desk | Overview, analytics, system, rules, tags and trends, configuration, feature flags, announcements, the bench room | A01–A03, A12, A14, A21–A23, A25 | |
| Ready to go live | Everything Laravel Cloud needs on the day funds arrive, tested locally (below) | | |

### Ready to go live

Koma isn't deployed until there's money for hosting (the owner's decision of 3 December 2026), so
this wave makes the first deploy a matter of following a list:

- The PHP baseline for benchmarks.
- The remaining scanners, run locally: Semgrep, OSV-Scanner, Trivy, ZAP, Nuclei and sqlmap.
- A tested production environment list for Laravel Cloud: every env var, with no secrets.
- Migrations proven from an empty database.
- The production realtime notes: what Reverb needs on Laravel Cloud for messages, calls and live.
- A step-by-step go-live checklist, in a new chapter of `docs/`.
- The Fable release gate, run against local.

**After funding**: the deploy to Laravel Cloud, the store listings and the app-store release.

**Testing the app locally.** The iOS simulator can't reach `https://koma.test` until Herd's root
certificate is in its keychain. It changes the simulator's trust settings, so the owner runs it, not
an agent: `xcrun simctl keychain <udid> add-root-cert <Herd CA pem>`.

## Owner decisions

**Decided by the owner**:

| Date | Decision |
|---|---|
| 3 December 2026 | Koma doesn't go live yet: there's no money for hosting. No deploy to Laravel Cloud and no app-store release until there's funding. Work stays on the local machine and GitHub, everything is fully tested locally, and everything is kept ready to go live on Laravel Cloud the moment funds arrive ([Ready to go live](#ready-to-go-live)) |

**Waiting for the owner** (nothing that depends on these is built until they're settled):

| Decision | What it unlocks |
|---|---|
| TMDB and YouTube API keys | Where to watch, official trailers and free episodes |
| The AniList permission email | Using AniList data in the catalogue |
| The player engine | The watch page |
| The production realtime choice | Realtime on Laravel Cloud, a go-live item; calls and live are built against local Reverb meanwhile |
| Who decides reports about the owner (or about a moderator's only senior) | Nobody outranks the owner, so such reports stay open for good, marked "Above your rank" (docs/17); a second owner-rank reviewer or an outside one would close them |

**Settled by default** (the owner can change any of them):

| Area | Default applied |
|---|---|
| Accounts | No API tokens for unverified accounts (a `403` and a fresh code instead); setup tokens last 24 hours |
| Joining | Never says an email is taken (that address is emailed instead); a taken handle is still named, as handles are public; /welcome has no favourite-series step |
| Codes | 10 sent and 30 wrong guesses per account a day; a new email stays pending until its code comes back |
| Password resets | Finish by the emailed link; the app may later claim `/reset/{token}` as a universal link |
| Appearance | Stays on the device; the app follows the phone, with no theme switch of its own |
| Messages | Encrypted at rest; a reported disappearing message waits for its decision (the sweep skips it while a report is open), then disappears; a message's report keeps no excerpt; a message is warned, suspended or banned over, never "removed" |
| Moderation | Removed pictures stay on the private disk; removed content isn't erased; restoring needs a rank at or above the remover's |
| Comments | A post's comment count counts only comments the reader can see |
| Catalogue | "Donghua" for Chinese animation and "Aeni" for Korean; sub and dub left out; fan requests not in the menu |
| Browse | A to Z by English title ignoring "The", accented titles under #; Newest means aired or airing; status shown as a chip only when no list covers it; The Desk drops genres that aren't in the menu when saving; a 200-page ceiling |
| Feed | Pull, not fan-out (revisit at 500 follows at p95 or a 5 ms query); unmarked posts about unwatched episodes are covered on Home; at most 2,000 follows; every watchlist status except dropped; your own posts included; Featured, Popular, Airing and Highest rated leave Home on the website but stay in the app; automatic scrolling for five pages, then a button; a Feed panel on The Desk's person page with no "view as"; 120 reads of Home a minute per fan |
| Notifications | Replies notify the thread's starter only; excerpts only of the fan's own words, never a message's; the cache, and so the rate limiter, stays on the `database` store until the owner chooses Redis for production; phone push (Firebase) waits for the owner |
| Search | No search of post text; no voice actors; Postgres trigram search now, Meilisearch later if it outgrows it |
| Safety | Suspending or banning over a post or comment also removes it; reporters hear "action taken" for any warning, suspension or ban; a fan never hears of a dismissed report; a mute hides a fan from lists but not from what you saved or searched |
| Rules | Moderators read them, admins and the owner change them; refusals name the word or site, holds never reveal the rule; held items sort right after urgent ones; staff aren't exempt; deleting a rule leaves its holds open |
| Clubs | A private club stays private (it can't be made public); a removal bans the fan from the club for 30 days; club posts are never tagged and stay off Home, explore and search; saved posts and the bell show them only to current members |
| Pages | Managers are private: a page's posts show the page, never who wrote them; blocks and mutes between fans don't hide them; a mention in one notifies nobody |
| Events | "Show only to people going" is off, so an in-person address is public unless the host ticks it; lowering the capacity removes nobody; the bell reminds a day and an hour before; live counts go to the host and up to 1,000 fans who answered |
| The Desk | Website only |
| The app (G) | Profile photos are chosen on the website; setup finished elsewhere signs the app out to sign in again; polls every 15 s on the inbox, 6 s in a conversation and 30 s on Home (the badge); the Messages tab sits between Series and Me; signing out, including after a `401`, clears the app lock |

## Dependency holds

| Package | Held at | Why | Lift when |
|---|---|---|---|
| nodemon (koma, dev only) | 3.1.11 | 3.1.14 brings a minimatch with an open advisory | A nodemon release without it |

## Open Fable findings

A track lists any finding it leaves open here when it merges, with the reason.

| Finding | Why it's open |
|---|---|
| **P1 (merge C, blocker):** reporting a page's post stores its writer as the target, so `/settings/safety` and `GET /me/reports` reveal a page manager | Found at the C merge gate on 3 Dec 2026; first fix of the next session |
| **P2 (merge C, blocker):** a block doesn't reach a fan-hosted event: the blocked fan still sees it, keeps the address, reminders and counts, and the host can't remove them | Same; first fix of the next session |
| P3–P12 (merge C, should-fix): manager consent and blocks, join-request blocks and re-rings, reminder re-sends and cost, live-count fan-out, comment reports in private clubs, the app's club picture address, club moderators deleting comments, B's rules on clubs and events, C's parity rows | Listed with fixes in the local `reports/Fable merge C.md`; fixed with P1 and P2 |
| M8 (merge D-E-F): the app has no screen for D's or F's endpoints | Track G built them (koma-mobile 6d32b5b); closes at G's merge gate |
| M12 (merge D-E-F): a typing signal is published inside the request | Nothing publishes in production yet; confirm the publish timeout or spawn the dispatch before realtime is switched on |
| S6 (D, docs/23): an invalid body answers `422` to a non-member, `404` for a missing conversation | Ids are sequential, so it reveals nothing counting wouldn't; membership first means hand validation in every write |
| S8 (D, docs/23): a group name no key opens answers `500` | Only reachable by retiring a key before the re-encrypt command reports 0 |
| S12 (D, docs/23): a socket stays subscribed after a ban or sign-out until it closes | Reverb can't revoke a subscription; signals carry ids only |
| E: the picker's folder is matched by name (`Gallery`) | The file must also be a real image under the size cap, so a name alone lets nothing through |
| E: screens may stay in the stack behind Sign in | Not reproduced on a device yet; track G reworks sign-in |
| E: a retried upload can post twice | Needs an idempotency key on `POST /posts` in koma, as messages have with `client_id` |
| A3: mentions can flood one fan | Low; bounded by the post and comment throttles |
| A4: several reads have no bucket of their own | Low; reads are cheap and bounded by their cursors |
| A5: the 2,000-follow cap is a read-then-write | Low; two follows at once can pass 2,000 by one |
| A6: `POST /notifications/read` without `id` marks everything read | Low; only the fan's own notifications |
| A10, A11, A16, A19: hold-to-react swallows the next click; the hover card doesn't follow the page; focus is lost after picking a reaction; the preview is a description only once open | Low; interaction polish, no data at stake |
| A12: tags whose lowercase form gains a combining mark answer 404 | Low; rare scripts only |
| A13: The Desk's feed health check can read a lot | Low; staff only, not measured |
| A14: a birthday notification says "today" forever | Low; wording |
| A17: reacting to or saving a post deleted a moment earlier | Low, uncertain |
| A18: notification switches can settle on a stale answer | Low; a second toggle corrects it |
| B3: link rules miss some ways to write a site | Minor; rules are a first line, reports the second |
| B4: a comment can be reported when its post or thread is hidden from the reporter | Minor; reporting reveals only that the comment exists |
| B5: the Proof desk and direct Desk actions take locks in opposite orders | Minor; rare, and a deadlock fails one request, which can be repeated |
| B6: lifting a suspension or ban marks every earlier one reversed | Minor; history wording only |
| B7: restoring held content from The Desk leaves its hold report open | Minor; deciding it closes it |
| B8: blocking or muting yourself reports success | Minor; nothing is stored |
| B9: the web profile of someone you blocked still sends their 推し and stamps | Minor; public data |
| B10: mention refusal can be sidestepped | Minor; a block still hides the post from them. Since the A-B-G gate (N11) the refusal and the notifications read mentions with one parser, full-width `＠` included |
| B11: block and mute lists have no cursor and ignore the fan's time zone | Minor; lists are short |
| B12: Proof desk suspensions and bans are audited only as `report.decided` | Minor; the entry holds the outcome |
| B13: rules read picture descriptions, but the case shows only the body | Minor; staff can open the post |
| B14: the block check for comments and reports isn't settled by the database | Minor; a block in the same instant as a comment |
| Merge A-B-D: the home feed's "new posts" pill isn't live | D's per-fan signal doesn't fit: it needs a fan-out to followers. The app polls `GET /feed/new`; the website refreshes on load |
| Merge A-B-D: reporters and the fan aren't notified of decisions; staff aren't alerted to urgent reports | A's notifications need an actor; these need actor-less kinds. Reporters see outcomes in Settings → Safety meanwhile |
| Merge A-B-D: a direct conversation with someone blocked stays in the inbox, read-only, and its unread messages still count | Nothing new can arrive in it; hiding it needs the same filter as requests on the inbox. Since A-B-G (N8) it's marked `closed` and the website shows no composer |
| Merge A-B-D: benchmarks not re-run after block filters were added to the feed, notifications and messages queries | Each filter is an indexed `NOT EXISTS`; re-run at the merge gate. A-B-G added more: the bell's post and comment checks (N4), the group text filter on a conversation, the inbox preview and the pulse (N1, N3) |
| A-B-G N8 (app): the app still offers a composer in a closed direct conversation | Low; the send answers `404`. The API now sends `closed`, so the Conversation screen can hide it with the block and mute screens |
| A-B-G N9: a message notification can outlive its message | Low; after the sweep deletes an unread disappearing message, the bell's line is cleared only from the bell. The sweep's recount could mark it read |
| A-B-G N10: in a group or a send, a block isn't re-checked under the conversation's lock | Low; same class as B14: a block committing in the same instant lets one message or invitation through, which the read-time filters then hide |
| G: NewMessage reuses one `client_id` after the recipient changes, so the server's dedupe could open the first conversation | Low; only after a send to the first recipient reached the server |
| G: revoking a token that couldn't be stored is tried only once | Low; the token is the fan's own and can be revoked under devices |
| G: a 3 s timeout on a password change or interests could orphan the new full token | Low; the same, the fan's own token under devices |
| G: the setup scope is kept only in the session, so a reinstall that keeps the Keychain treats a setup token as full | Low; the server still limits a setup token, which lasts 24 hours |
| G: drafts are keyed by handle, not user id, so a rename orphans them | Low; unsent drafts on that phone only |
| G: polls have no offline backoff (one 3 s call per tick) | Low; battery, not data |
| G: leaving a group leaves the dead conversation on the back stack | Low; navigation only |
| G: `data('status')` and `data('message')` not yet checked against being set from a deep-link query | Low; to verify; the worst case is a notice with forged text |
| C S4: a manager is added, or a club or page handed over, without the other fan agreeing | Only the owned-limit check landed; the invitation to accept or decline, and a way to close an empty club or page, are open |
| C S8: a club ban can't be lifted early | Removal bans for 30 days by default; there's no route for a moderator to lift it sooner |
| C N1: a hostile cursor (`NaN`, `i64::MIN`) on club members or friends answers 500 | Low; only the sender's own request fails |
| C N2: owned and upcoming limits are read then written | Low; the throttles bound it |
| C N3: two handovers at once, or a rename racing a review, answer 500 | Low; the data stays right |
| C N4: `managed_by` drops suspended pages without saying so | Low; managers aren't told why a page went |
| C N5: unfollowing a suspended page answers 200 with its count | Low; leaving is fine |
| C N6: an author's pictures on a suspended page are broken links | Low; the page is suspended |
| C N7: private club pictures have no `Cache-Control: private, no-store` | Minor; a browser or proxy may keep a copy after access ends |
| C N8: a club's or page's event depends on the fan who made it; a page's event list can end early | Low; seed and factory rows show the cursor repeat |
| C N9: an answer racing a cancellation can land on the cancelled event | Low; the check isn't in the locked `UPDATE` yet |
| C N11: every manager sees the verification evidence and staff notes | Low; owner-only is worth considering |
| C N12: times written by SQL `now()` are labelled UTC | Right on UTC sessions (SQLx's default); off by the offset on any other |
| C N13: with 20 pinned notices a new notice is dropped while the reply says it was posted | Low; cap pins |
| C N14: the friends sort has no index; suggestions can come up short; Desk reasons can be only spaces | Low |
| Merge C: the club manage page still lists blocked members | Moderators act on every member; the member list others read hides them |
| Merge C: live event counts reach at most 1,000 fans who answered | Others see the counts on their next load |
| Merge C: benchmarks not re-run after the club and page filters reached A's lists | Each filter is an `IS NULL` or an indexed `EXISTS`; re-run at the merge gate |
