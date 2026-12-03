# Koma コマ

**Every series. Every character. No spoilers.** Koma is an open-source social network for anime fans, built with
[Laravel for Rust](https://laravel.com/rust), React and PostgreSQL. It is also a teaching repository:
every feature lands with its admin pages, its mobile screens, millions of rows of seed data,
benchmarks, security scans and a chapter in this README, so you can see how a real application is
built on this stack, not just a to-do list.

**Koma is two repositories:**

| Repository | What it holds |
|---|---|
| vipertecpro/koma (this one) | The server: the web app, the JSON API, The Desk, the database, seeders, benchmarks, security scans and the [docs](docs). Laravel for Rust. |
| [vipertecpro/koma-mobile](https://github.com/vipertecpro/koma-mobile) | The phone app for iOS and Android: NativePHP (Laravel PHP on the phone) with React screens, talking to this server's API. |

> **Status: milestone 3 of 11, in progress.** You can join, verify your email with a code, log in with
> optional two-step sign-in, build a profile and follow people. Browse **3,000 real anime and their
> characters** built from open data, each page in its series' own colour, keep a watchlist, and see
> the **spoiler shield** cover episodes you haven't watched yet.
> Staff run The Desk: people search over a million accounts, moderation, roles, the catalogue and an
> audit log. Fans write posts with pictures, tag the episode they're about and mark spoilers, which
> stay covered for anyone who hasn't seen that episode, then comment and reply in threads under
> each other's posts. The home feed comes next. See
> [the roadmap](#roadmap).

## What you'll learn here

- How **Laravel for Rust** maps onto the Laravel you already know, and where it differs.
- How to run a Rust web app behind **Laravel Herd** at `https://koma.test`.
- How to give an app **least-privilege database roles** instead of one superuser.
- How to seed **46 million rows in minutes** with PostgreSQL `COPY`, deterministically, and why you
  drop indexes before a bulk load.
- How to keep **counters exact** without counting rows, and pick the right index for each filter.
- How to build a **design system without a UI kit**: tokens, fonts, components and motion, shared with
  a mobile app, with every series' pages coloured from its own poster.
- How to build a **real catalogue from open data** (Wikidata, Wikipedia, the anime-offline-database) while
  respecting each source's licence, and why some popular APIs were left out.
- How to **benchmark** a web app honestly, and how to keep it **secure** with automated scans.
- How a **NativePHP** mobile app can share a React design system with a Rust backend.

## Quick start

You need [Laravel Herd](https://herd.laravel.com) 2.3 or later (it includes the `laravel` CLI),
Rust 1.99 or later (`rustup update`), Node 26 and PostgreSQL 18 running on `127.0.0.1:5432`.

```bash
git clone https://github.com/vipertecpro/koma.git && cd koma
npm install
scripts/setup-postgres.sh          # creates the koma database and its three roles, writes .env
scripts/db.sh migrate              # runs migrations as the owner role
cargo run --release -- koma:catalogue  # optional: 3,000 real anime and their casts from open data (~15 min, cached)
scripts/db.sh koma:seed            # 2,000 fans; real series if you ran koma:catalogue, invented ones otherwise
brew services start mailpit        # local inbox for verification codes, http://127.0.0.1:8025
herd link koma && herd secure koma # serves https://koma.test
```

Open <https://koma.test> and log in as `demo@koma.test` with the password `password` (a seeded
owner account; five more staff accounts are listed in [docs/04](docs/04-accounts-and-the-desk.md#try-it)).
Herd starts the app on the first request and stops it when idle. Without
Herd, run `laravel dev` and open <http://127.0.0.1:8000>.

Run the checks the way CI does:

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
npm run types:check && npm run check && npm run build
```

## How it fits together

```
koma/
├── src/                      the Laravel for Rust app, laid out as the framework docs describe
│   ├── app.rs                configuration: migrations, auth, mailers, services, middleware
│   ├── routes/               web.rs, api.rs (/api/v1), channels.rs, throttles.rs (rate limiters)
│   ├── http/handlers/        one module per resource, CRUD verbs only; extra operations are
│   │                         sub-resources (followers.rs, watched_episodes.rs, oshi.rs)
│   ├── http/middleware/      Inertia shared props, security headers
│   ├── http/resources.rs     the shapes pages and the API receive; models never go out whole
│   ├── actions/              plain async functions handlers share (posts::draft, sign_in, …)
│   ├── models/               one model per file, with its factory and policy
│   ├── services/             app services, such as the API token guard
│   ├── config/               #[derive(Section)] config structs read from .env
│   ├── console/              koma:seed, koma:catalogue
│   ├── catalogue/            the real-anime importer (anime-offline-database, Wikidata, Wikipedia)
│   ├── seeding/              the COPY engine behind koma:seed
│   ├── events/, listeners/   empty until a slice needs them
│   └── support/              small helpers: artwork URLs, genres, permissions, Mailpit
├── database/
│   ├── migrations/           Rust migrations, compiled into the binary, forward-only
│   └── seeders/              #[seeder] functions only: db:seed creates the demo account
├── resources/js/pages/       Inertia pages: Series/Show.tsx renders "Series/Show"
├── resources/js/             layouts, components, line art
├── packages/ui/              @koma/ui: tokens, fonts, components, motion
├── tests/                    feature tests (#[laravel::test]), one file per slice
├── benchmarks/               oha, k6, ab and hyperfine scripts, budgets, results
├── security/                 gitleaks, cargo audit, cargo deny, npm audit, scanners
├── scripts/                  Postgres setup, database commands as the owner role
└── docs/                     learning chapters
```

One compiled binary serves the React pages, the JSON API for the
[mobile app](https://github.com/vipertecpro/koma-mobile), and (from milestone 4)
WebSockets. Read [docs/01-laravel-for-rust-for-laravel-developers.md](docs/01-laravel-for-rust-for-laravel-developers.md)
for a side-by-side map of Laravel PHP and Laravel for Rust.

## The database: three roles, not one superuser

[`scripts/setup-postgres.sh`](scripts/setup-postgres.sh) creates one database and three roles:

| Role | Can | Used by |
|---|---|---|
| `koma_owner` | create and change tables | migrations and seeders, through `scripts/db.sh` |
| `koma_app` | read and write rows only | the running app (`DATABASE_URL`) |
| `koma_test` | create databases | `cargo test`, which gives each test its own copy |

If the app is ever tricked into running SQL it shouldn't, it still can't drop a table. Try it:
`psql -U koma_app -d koma -c "create table nope(id int)"` fails with `permission denied`.
[docs/02-database-roles-and-seeding.md](docs/02-database-roles-and-seeding.md) explains the grants line by line.

## 46 million rows in four and a half minutes

`koma:seed` builds rows in Rust and streams them into Postgres with `COPY` over eight connections.
Every worker gets its own slice of ids and its own random stream, so the same seed always produces
the same rows on every machine. That keeps benchmarks comparable.

```bash
scripts/db.sh koma:seed --profile showcase
```

| What | Rows | Time |
|---|---:|---:|
| Fans | 1,000,000 | 9.2 s |
| Follows | 24,978,765 | 76.0 s |
| Series and episodes | 3,000 and 37,813 | 0.2 s |
| Watchlist entries | 20,021,894 | 39.5 s |
| Rebuilding indexes and keys after loading | | 136.7 s |
| **Total** | **about 46 million** | **4 min 30 s** |

The big tables are loaded with their indexes dropped and rebuilt afterwards, which turned a
25-minute seed into a four-and-a-half-minute one.
[Chapter 02](docs/02-database-roles-and-seeding.md#load-first-index-after) explains why.

Measured on an Apple M5 (10 cores, 16 GB) with a release build; the seeder peaked at 311 MB of
memory. All seeded accounts share one bcrypt hash; hashing a million passwords at cost 12 would take
days. Every fan's name is an ordinary invented human name. The real catalogue is fetched to your
machine by `koma:catalogue` and never committed; without it, the seeder invents series, so the
repository carries no one else's work. [Chapter 06](docs/06-real-catalogue-and-characters.md)
explains the sources and their licences.

## The design system

Quiet chrome, loud art. The interface is dark first, with hairline borders and a single sakura
accent, so posters and characters carry the colour. Then each series brings its own: the importer
takes a colour from every poster, and that series' pages (hero, actions, progress, even its
characters' pages) take on that hue. Characters get the room a title card gives them: a large
portrait with their native name set huge behind it in mincho. Open <https://koma.test/design> for
the living style guide.

- **No UI kit and no animation library.** Components are plain React with plain CSS in
  [`packages/ui`](packages/ui/src), so the mobile app uses them without sharing Tailwind.
- **One colour per series** through a single custom property, `--k-series`, mixed into everything
  else with `color-mix()`.
- **Self-hosted fonts**: Geist, Geist Mono, Zen Kaku Gothic New and Shippori Mincho, all
  OFL-licensed, with Japanese split by character range.

[docs/03-design-system.md](docs/03-design-system.md) walks through the tokens and each component.

## Accounts and The Desk

Joining, email codes, two-step sign-in with authenticator apps, profiles with photos re-encoded in
Rust, follows with exact counters, mobile sign-in tokens stored only as hashes, and The Desk for
staff: role-based permissions behind an async policy that answers 404 to outsiders, people search
over a million accounts, and an audit log the app's own database role can't edit or delete.
[docs/04-accounts-and-the-desk.md](docs/04-accounts-and-the-desk.md) walks through each piece.

## Series and the spoiler shield

A catalogue of real series and characters (or invented ones with drawn covers), a watchlist on every profile, and
one small, fully tested rule that decides whether an episode's discussion stays covered for you:
it lifts once you've watched that far, or once the episode is older than the series' spoiler window.
Watcher counts stay exact through a single upsert that reports whether it inserted
(`RETURNING (xmax = 0)`), and title, genre and popularity each have an index that fits.
[docs/05-series-and-the-spoiler-shield.md](docs/05-series-and-the-spoiler-shield.md) explains it.

## Real anime from open data

`koma:catalogue` builds 3,000 anime and their casts from the anime-offline-database (ODbL; started
by manami-project and continued by cedya77 since July 2026), Wikidata (CC0) and Wikipedia
(CC BY-SA): titles in English and Japanese, studios, seasons, scores, synopses, and up to 16
characters per show with their voices and biographies. Poster and character
art are linked from their original hosts, never copied, and `KOMA_REMOTE_ART=false` turns them off.
AniList, Jikan and Kitsu were left out because their terms forbid this use.
[docs/06-real-catalogue-and-characters.md](docs/06-real-catalogue-and-characters.md) covers the
sources, the ranking, the four-step Wikidata import, and the colour taken from each poster.

## 推し, birthdays and pilgrimage

Each fan can choose one 推し (oshi), the character they hold dearest: it heads their home, their
profile and their fan card, and the character's page counts every fan who chose them. Birthdays
come from Wikidata and are kept on Japan time, when the official art goes up; on the day, fans wish
the character a happy birthday together. Real places from each story (Wikidata's narrative
locations) form a stamp book: the phone measures the distance, and Koma only hears which place was
stamped, never where the fan is. The app reminds fans of their 推し's birthday and of new episode
days with notifications the phone sets itself, scans fan cards' QR codes, and can lock behind
Face ID or a fingerprint.
[docs/07-oshi-birthdays-and-pilgrimage.md](docs/07-oshi-birthdays-and-pilgrimage.md) explains it.

## Posts and comments

Fans post about an episode, a series or anything else, with up to four pictures (redrawn on the
server, so a photo's GPS position never survives). A post that gives an episode away stays covered
for anyone who hasn't seen it: its text isn't hidden in the page, it isn't sent at all. Under each
post, fans comment and reply in threads; the conversation loads just after the post, so a post with
hundreds of comments opens as fast as one with none, and a comment marked as a spoiler is covered
by the same rule as its post. Authors delete their own words and can clear comments under their
own posts; moderators remove and restore from The Desk.
[docs/09-posts.md](docs/09-posts.md) and [docs/10-comments-and-replies.md](docs/10-comments-and-replies.md)
explain it.

## Benchmarks

[`benchmarks/run.sh`](benchmarks/run.sh) builds a release binary, serves it on its own port, warms
it up, runs each scenario three times with [oha](https://github.com/hatoo/oha) and reports the
median, keeping the raw output. Budgets in [`benchmarks/budgets.json`](benchmarks/budgets.json) fail
the check when a change makes a page slower. See [benchmarks/README.md](benchmarks/README.md) for the
method and the latest results in [`benchmarks/results/`](benchmarks/results).

Milestone 2, a release build serving from the full showcase data: 1,000,000 fans, 25 million follows,
3,000 series and 20 million watchlist entries.

| Request | req/s | p50 | p95 | p99 | Peak memory |
|---|--:|--:|--:|--:|--:|
| `GET /up` (health) | 175,927 | 0.26 ms | 0.52 ms | 0.76 ms | 32 MB |
| `GET /api/v1/meta` (JSON) | 137,838 | 0.34 ms | 0.63 ms | 0.91 ms | 38 MB |
| `GET /` (React page, one Postgres query) | 33,766 | 1.46 ms | 1.79 ms | 2.00 ms | 63 MB |
| `GET /design` (React page) | 67,895 | 0.71 ms | 1.19 ms | 1.64 ms | 58 MB |
| `GET /@demo` (profile) | 28,186 | 1.71 ms | 2.25 ms | 2.62 ms | 61 MB |
| `GET /@demo/followers` (first page of 213,659) | 10,755 | 4.56 ms | 5.61 ms | 6.36 ms | 70 MB |
| `GET /series` (most-watched first) | 13,789 | 3.54 ms | 4.30 ms | 4.71 ms | 71 MB |
| `GET /series?q=academy` (trigram search) | 10,518 | 4.69 ms | 5.67 ms | 6.26 ms | 63 MB |
| `GET /series?genre=Mecha` (JSONB filter) | 11,921 | 4.09 ms | 5.30 ms | 6.16 ms | 63 MB |
| `GET /series/starfall-academy` | 17,912 | 2.76 ms | 3.37 ms | 3.79 ms | 61 MB |
| `GET /series/starfall-academy/ep/1` (spoiler check) | 21,945 | 2.25 ms | 2.74 ms | 3.10 ms | 61 MB |

oha with 50 connections for 10 s, median of three runs, signed out with cookie sessions, on an Apple
M5 (10 cores, 16 GB) on mains power. The server idles at 23 MB. Every page is inside its budget
(p95 under 60 ms, at least 1,000 req/s). [`2026-12-02-all-2`](benchmarks/results/2026-12-02-all-2)
records the exact conditions, and [`2026-12-02-all`](benchmarks/results/2026-12-02-all) holds the M0
baseline.

## Security

[`security/run.sh`](security/run.sh) checks the history for leaked secrets (gitleaks), Rust
dependencies for advisories and licences (cargo audit, cargo deny), npm packages (npm audit) and the
code itself (clippy, warnings as errors). Container-based scanners (Semgrep, OSV-Scanner, Trivy,
OWASP ZAP, Nuclei, sqlmap) join in milestone 8. Reports live in [`security/reports/`](security/reports).
The app also sends a referrer policy, a permissions policy and a cross-origin opener policy on every
response; a strict Content Security Policy arrives with milestone 8.

## The mobile app

The phone app lives in its own repository,
[vipertecpro/koma-mobile](https://github.com/vipertecpro/koma-mobile). It is a NativePHP app:
Laravel PHP running on the phone, with its screens in React using the same `@koma/ui` package. It
talks to Koma's `/api/v1` server-to-server from the on-device Laravel, so there's no browser CORS
to manage.

This repository owns the design system. The app keeps a copy in its own `packages/ui`. After you
change [`packages/ui`](packages/ui), run `npm run ui:sync` in a `koma-mobile` checkout next to this
one, and commit the copy there.

## Roadmap

Each milestone is a vertical slice: the feature, its admin pages in **The Desk**, its mobile
screens, full-size seed data, benchmarks and a docs chapter.

| | Milestone | |
|---|---|---|
| M0 | Foundations | done |
| M1 | Accounts and profiles | done |
| M2 | Series, watchlist and the spoiler shield | done |
| M3 | Posts, feed, reactions and episode discussions | in progress |
| M4 | Messages and group chats | |
| M5 | Voice and video calls | |
| M6 | Reels, stories and the media pipeline | |
| M7 | Live streaming | |
| M8 | Clubs and pages | |
| M9 | Events and the market | |
| M10 | Discovery, notifications, settings and the rest of The Desk | |
| M11 | Launch: full benchmarks against a PHP twin, full security sweep | |

[docs/00-plan.md](docs/00-plan.md) has the full plan: research, every customer and admin page, the
architecture and the decisions behind it.

## Continuous integration

CI runs locally with Muryōkūsho, the maintainer's own runner, on every push. GitHub Actions is off
for this repository. [`.github/workflows/ci.yml`](.github/workflows/ci.yml) still documents every
step, so you can enable Actions on a fork and get the same checks.

## License

MIT. See [LICENSE.md](LICENSE.md). The fonts are under the SIL Open Font License.
