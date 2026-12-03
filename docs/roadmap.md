# The roadmap: everything Koma needs, and where it stands

This is the one list of what a finished Koma contains. Page ids (C for fans, A for The Desk) come
from [the plan](00-plan.md). Each merge into main updates this file in the same commit, and so
does any owner decision, dependency hold or open Fable finding. Feature-by-feature parity between
the website, the API and the app is in [`parity.md`](parity.md); the rules are in
[`rulebook.md`](rulebook.md).

✓ done · ◐ partly · ⧗ being built · · not started

Last updated: 4 December 2026.

## Built, on main

| Area | Pages | Website | API | App | Fable gates | Docs |
|---|---|---|---|---|---|---|
| Foundations: design system, seeding, benchmarks, scanners | C01 | ✓ | ✓ | n/a | Security pass | 02, 03 |
| Accounts, profiles, follows, settings | C02–C07, C22, C26, C51 · A04–A08 | ✓ | ✓ | ◐ G | Security pass (ch. 08), Track ✓ (F) | 04, 08, 24 |
| Series, episodes, watchlist, spoiler shield | C13–C15 | ✓ | ✓ | ◐ G | Security pass (ch. 08) | 05 |
| A real catalogue from open data | | ✓ | ✓ | ✓ | Security pass | 06 |
| 推し, birthdays, pilgrimage stamps, fan card | | ✓ | ✓ | ◐ G | Security pass (ch. 08) | 07 |
| Posts and The Desk's content queue | C07, C10, C11 · A09 | ✓ | ✓ | ✓ | Track ✓ | 09 |
| Comments and replies | C11 | ✓ | ✓ | ✓ | Track ✓ | 10 |
| Browse | C13 | ✓ | ✓ | ✓ | Plan ✓, Track ✓ | 11 |
| One brand for both apps | | ✓ | n/a | ✓ | Track ✓, Merge ✓ (D-E-F) | 03 |
| D: realtime updates, messages, message requests, groups | C27–C30 · A13 | ✓ | ✓ | ⧗ G | Track ✓, Merge ✓ (D-E-F) | 22, 23 |
| E: the app rebuilt as native SuperNative screens, with the shared brand | every app screen | n/a | n/a | ✓ | Track ✓, Merge ✓ (D-E-F) | koma-mobile |
| F: the API for every website feature the app lacked: sign up, verify, reset, onboarding, a fan's watchlist, edit profile, email and password, two-step, browsers and devices, others' fan cards | | n/a | ✓ | ⧗ G | Track ✓, Merge ✓ (D-E-F) | 24 |

**App** follows [`parity.md`](parity.md): track E's native screens cover every row marked ✓. A
row marked ◐ G or ⧗ G has API endpoints with no native screen yet; track G builds them.

## Being built: the parallel tracks

Each track works in its own copy, ends with a Fable track review, and is merged by the coordinator,
who then runs the Fable merge gate.

| Track | Area | Pages | Fable gates | Docs |
|---|---|---|---|---|
| A | Home feed, reactions, saved, hashtags, notifications, explore, search, quick search, hover previews | C09, C12, C47–C50 | Plan ✓ | 12–15 |
| B | Block and mute, reports, appeals, legal pages, error pages | C08, C52, C53 · A10, A11 | | 16–17 |
| C | Friends, clubs, pages and verification, events, market | C25, C33–C46 · A16–A19 | | 18–21 |
| G | Native app screens for the merged API: sign up, verify, reset, onboarding, settings, a fan's watchlist and card, messages (polling via `/conversations/pulse`) | | | koma-mobile |

**Merge notes.** Tracks B, C and D each made one koma-mobile commit of React screens (block and
mute, friends, realtime in the web view) before the switch to a native app reached them. Those
commits are not merged: track E's native app replaces the React one, and native screens for those
areas follow once their server side is on main (track G for D's messages). F, D and E are merged;
on koma, A, B and C follow one at a time, because they change the same shared files. B wires the
block-filter markers (`// track B: block filter goes here`) on both doors.

## Still to build

| Wave | Area | Pages | Waits on |
|---|---|---|---|
| Media | Reels, the reel studio, stories, gallery, albums, the media pipeline | C16–C18, C23, C24 · A24 | |
| Calls | Voice and video calls | C31, C32 · A15 | The production realtime choice |
| Live | Live streams | C19–C21 · A15 | The production realtime choice |
| Watch | The watch page and watching together, with legal streams only | | The player engine, TMDB and YouTube keys |
| Catalogue | The weekly airing schedule, fan requests reviewed in The Desk, voice actors, series history | A20 | The AniList permission reply |
| The Desk | Overview, analytics, system, rules, tags and trends, configuration, feature flags, announcements, the bench room | A01–A03, A12, A14, A21–A23, A25 | |
| Launch | The PHP baseline for benchmarks, the remaining scanners (Semgrep, OSV-Scanner, Trivy, ZAP, Nuclei, sqlmap), store listings, the Fable release gate, the deploy | | The owner's OK to deploy |

## Owner decisions

**Waiting for the owner** (nothing that depends on these is built until they're settled):

| Decision | What it unlocks |
|---|---|
| TMDB and YouTube API keys | Where to watch, official trailers and free episodes |
| The AniList permission email | Using AniList data in the catalogue |
| The player engine | The watch page |
| The production realtime choice | Calls, live, and realtime at scale |

**Settled by default** (the owner can change any of them):

| Area | Default applied |
|---|---|
| Accounts | No API tokens for unverified accounts (a `403` and a fresh code instead); setup tokens last 24 hours |
| Joining | Never says an email is taken (that address is emailed instead); a taken handle is still named, as handles are public; /welcome has no favourite-series step |
| Codes | 10 sent and 30 wrong guesses per account a day; a new email stays pending until its code comes back |
| Password resets | Finish by the emailed link; the app may later claim `/reset/{token}` as a universal link |
| Appearance | Stays on the device; the app follows the phone |
| Messages | Encrypted at rest; a reported disappearing message is still deleted by the sweep |
| Moderation | Removed pictures stay on the private disk; removed content isn't erased; restoring needs a rank at or above the remover's |
| Comments | A post's comment count counts only comments the reader can see |
| Catalogue | "Donghua" for Chinese animation and "Aeni" for Korean; sub and dub left out; fan requests not in the menu |
| Browse | A to Z by English title ignoring "The", accented titles under #; Newest means aired or airing; status shown as a chip only when no list covers it; The Desk drops genres that aren't in the menu when saving; a 200-page ceiling |
| Feed | Pull, not fan-out (revisit at 500 follows at p95 or a 5 ms query); unmarked posts about unwatched episodes are covered on Home; at most 2,000 follows; every watchlist status except dropped; your own posts included; Featured, Popular, Airing and Highest rated leave Home on the website but stay in the app; automatic scrolling for five pages, then a button; a Feed panel on The Desk's person page with no "view as"; 120 reads of Home a minute per fan |
| The Desk | Website only |

## Dependency holds

| Package | Held at | Why | Lift when |
|---|---|---|---|
| nodemon (koma, dev only) | 3.1.11 | 3.1.14 brings a minimatch with an open advisory | A nodemon release without it |

## Open Fable findings

A track lists any finding it leaves open here when it merges, with the reason.

| Finding | Why it's open |
|---|---|
| M8 (merge D-E-F): the app has no screen for D's or F's endpoints | Track G builds them; until then those parity rows block any release |
| M12 (merge D-E-F): a typing signal is published inside the request | Nothing publishes in production yet; confirm the publish timeout or spawn the dispatch before realtime is switched on |
| S6 (D, docs/23): an invalid body answers `422` to a non-member, `404` for a missing conversation | Ids are sequential, so it reveals nothing counting wouldn't; membership first means hand validation in every write |
| S8 (D, docs/23): a group name no key opens answers `500` | Only reachable by retiring a key before the re-encrypt command reports 0 |
| S12 (D, docs/23): a socket stays subscribed after a ban or sign-out until it closes | Reverb can't revoke a subscription; signals carry ids only |
| E: the picker's folder is matched by name (`Gallery`) | The file must also be a real image under the size cap, so a name alone lets nothing through |
| E: screens may stay in the stack behind Sign in | Not reproduced on a device yet; track G reworks sign-in |
| E: a retried upload can post twice | Needs an idempotency key on `POST /posts` in koma, as messages have with `client_id` |
