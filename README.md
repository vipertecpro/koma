# Koma コマ

**Every post is a panel.** Koma is an open-source social network for anime fans, built with
[Laravel for Rust](https://laravel.com/rust), React and PostgreSQL. It is also a teaching repository:
every feature lands with its admin pages, its mobile screens, millions of rows of seed data,
benchmarks, security scans and a chapter in this README, so you can see how a real application is
built on this stack, not just a to-do list.

> **Status: milestone 1 of 11.** You can join, verify your email with a code, log in with
> optional two-step sign-in, build a profile, follow people, and manage it all from settings.
> Staff run The Desk: people search over a million accounts, suspensions, bans, badges, roles and an
> audit log. Series and the spoiler shield arrive in milestone 2. See [the roadmap](#roadmap).

## What you'll learn here

- How **Laravel for Rust** maps onto the Laravel you already know, and where it differs.
- How to run a Rust web app behind **Laravel Herd** at `https://koma.test`.
- How to give an app **least-privilege database roles** instead of one superuser.
- How to seed **a million rows in seconds** with PostgreSQL `COPY`, deterministically.
- How to build a **design system without a UI kit**: tokens, fonts, components and motion, shared with
  a mobile app.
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
scripts/db.sh koma:seed            # 2,000 fans; add --profile showcase for 1,000,000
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
├── src/                    the Laravel for Rust app
│   ├── app.rs              configuration: migrations, auth, routing, middleware
│   ├── routes/             web.rs, api.rs (/api/v1), channels.rs
│   ├── http/handlers/      one module per resource, lean CRUD actions
│   ├── http/middleware/    Inertia props, security headers
│   ├── models/             models with their factories (and, later, policies)
│   └── console/            koma:seed
├── database/
│   ├── migrations/         Rust migrations, compiled into the binary, forward-only
│   └── seeders/            db:seed (demo account) and the COPY seeding engine
├── resources/js/           React pages (Inertia), layouts, line art
├── packages/ui/            @koma/ui: tokens, fonts, components, motion
├── mobile/                 the NativePHP app (Laravel PHP on the phone)
├── benchmarks/             oha, k6, ab and hyperfine scripts, budgets, results
├── security/               gitleaks, cargo audit, cargo deny, npm audit, scanners
├── scripts/                Postgres setup, database commands as the owner role
└── docs/                   learning chapters
```

One compiled binary serves the React pages, the JSON API for the mobile app, and (from milestone 4)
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

## A million fans in under eight seconds

`koma:seed` builds rows in Rust and streams them into Postgres with `COPY` over eight connections.
Every worker gets its own slice of ids and its own random stream, so the same seed always produces
the same rows on every machine. That keeps benchmarks comparable.

```bash
scripts/db.sh koma:seed --profile showcase
# Hashed the shared password once in 181 ms.
# Seeding 1000000 fans over 8 connections...
# 1000000 fans in 7.65s (130645 rows/s, 8 connections). Demo login: demo@koma.test / password
```

Measured on an Apple M5 (10 cores, 16 GB) with a release build and every unique index in place. All
seeded accounts share one bcrypt hash; hashing a million passwords at cost 12 would take days. Every
name is an ordinary human name, and every series, character and image in Koma is invented, so the
repository carries no one else's work.

## The design system

Koma looks like a printed manga: ink-bordered panels, screentone instead of gradients, speech
balloons, and sound-effect lettering for reactions (ドキドキ love it, 尊い precious, ワクワク hyped). Open
<https://koma.test/design> for the living style guide.

- **No UI kit and no animation library.** Components are plain React with plain CSS in
  [`packages/ui`](packages/ui/src), so the mobile app uses them without sharing Tailwind.
- **Native motion only**: animatable CSS custom properties (images ink in through growing screentone
  dots), View Transitions (a diagonal panel cut), the Web Animations API and CSS spring easing with
  `linear()`. All of it turns off with reduced motion.
- **Self-hosted fonts**: Dela Gothic One, Rampart One, Zen Kaku Gothic New, Yusei Magic and
  DotGothic16, all OFL-licensed with Japanese support, split by character range.

[docs/03-design-system.md](docs/03-design-system.md) walks through the tokens and each component.

## Accounts and The Desk

Joining, email codes, two-step sign-in with authenticator apps, profiles with photos re-encoded in
Rust, follows with exact counters, mobile sign-in tokens stored only as hashes, and The Desk for
staff: role-based permissions behind an async policy that answers 404 to outsiders, people search
over a million accounts, and an audit log the app's own database role can't edit or delete.
[docs/04-accounts-and-the-desk.md](docs/04-accounts-and-the-desk.md) walks through each piece.

## Benchmarks

[`benchmarks/run.sh`](benchmarks/run.sh) builds a release binary, serves it on its own port, warms
it up, runs each scenario three times with [oha](https://github.com/hatoo/oha) and reports the
median, keeping the raw output. Budgets in [`benchmarks/budgets.json`](benchmarks/budgets.json) fail
the check when a change makes a page slower. See [benchmarks/README.md](benchmarks/README.md) for the
method and the latest results in [`benchmarks/results/`](benchmarks/results).

The M0 baseline, a release build serving from a database of 1,000,000 fans:

| Request | req/s | p50 | p95 | p99 | Peak memory |
|---|--:|--:|--:|--:|--:|
| `GET /up` (health) | 178,950 | 0.24 ms | 0.53 ms | 0.97 ms | 23 MB |
| `GET /api/v1/meta` (JSON) | 153,712 | 0.31 ms | 0.51 ms | 0.77 ms | 29 MB |
| `GET /` (React page, one Postgres query) | 36,576 | 1.31 ms | 1.73 ms | 2.16 ms | 53 MB |
| `GET /design` (React page) | 74,790 | 0.64 ms | 1.09 ms | 1.45 ms | 49 MB |

oha with 50 connections for 10 s, median of three runs, cookie sessions, on an Apple M5 (10 cores,
16 GB). The server idles at 21 MB. This run was on battery right after a release build, so treat it as
a floor; [`2026-12-02-all`](benchmarks/results/2026-12-02-all) records the exact conditions.

## Security

[`security/run.sh`](security/run.sh) checks the history for leaked secrets (gitleaks), Rust
dependencies for advisories and licences (cargo audit, cargo deny), npm packages (npm audit) and the
code itself (clippy, warnings as errors). Container-based scanners (Semgrep, OSV-Scanner, Trivy,
OWASP ZAP, Nuclei, sqlmap) join in milestone 8. Reports live in [`security/reports/`](security/reports).
The app also sends a referrer policy, a permissions policy and a cross-origin opener policy on every
response; a strict Content Security Policy arrives with milestone 8.

## The mobile app

[`mobile/`](mobile) is a NativePHP app: Laravel PHP running on the phone, with its screens in React
using the same `@koma/ui` package. It talks to Koma's `/api/v1` server-to-server from the on-device
Laravel, so there's no browser CORS to manage. See [mobile/README.md](mobile/README.md).

## Roadmap

Each milestone is a vertical slice: the feature, its admin pages in **The Desk**, its mobile
screens, full-size seed data, benchmarks and a docs chapter.

| | Milestone | |
|---|---|---|
| M0 | Foundations | done |
| M1 | Accounts and profiles | done |
| M2 | Series, watchlist and the spoiler shield | next |
| M3 | Posts, feed, reactions and episode discussions | |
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
