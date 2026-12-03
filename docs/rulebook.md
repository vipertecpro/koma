# The Koma rulebook

These rules apply to everyone who changes Koma, person or agent, in both repositories: **koma**
(the server and the website) and **[koma-mobile](https://github.com/vipertecpro/koma-mobile)**
(the phone app). Agents load this file at the start of every session. When a rule changes, change
it here in the same commit. Where these rules and a habit disagree, the rules win.

The aim is a product that's finished: every feature works on the website and in the app, is safe,
holds up when things go wrong, and is written down. No process guarantees zero bugs, so this one
catches them in layers: the builder's own checks, tests, Fable's reviews, scanners and Muryōkūsho.

## 1. Two products, one contract

- **koma**: Laravel for Rust, React and TypeScript through Inertia, PostgreSQL. It's the only
  server, and it owns the data, the rules and `/api/v1`.
- **koma-mobile**: Laravel and NativePHP Mobile v4, with SuperNative screens (PHP and Blade
  rendered as SwiftUI and Jetpack Compose). No React, Inertia, Vite, TypeScript or web view.
- They share **only `/api/v1`** and the brand file `design/tokens.json`. No shared front-end code.
- **In step**: a fan-facing feature is done when it works on both. Every feature has a row in
  [`parity.md`](parity.md), and nothing is deployed or sent to the stores while a row has a gap.
  The Desk (staff tools) stays on the website.
- **API changes within v1 are additive.** Never remove or rename a field an app version may read;
  add a new one and keep the old until no supported app reads it.

## 2. Security first

Every change is read as an attacker would read it before it's read for anything else.

- **Who can see this?** Every route goes through a policy. Every route has an authorization test
  that tries another fan's id (IDOR), a suspended fan, a blocked fan and a guest.
- **Spoilers and private data never leave the server.** Hide in SQL or the resource, never in
  React or Blade. API responses carry only what the screen shows: no email addresses, no other
  fans' settings, no internal ids beyond what's needed.
- **Every write has a named throttle bucket** in `src/routes/throttles.rs`, sized to what a person
  does by hand. API buckets count per fan, after the token guard.
- **Input is typed and bounded**: `Valid<T>` bodies, `Query<T>` with caps on length, page depth and
  list sizes. SQL only through bound parameters.
- **Races are settled by the database**: one atomic statement, a unique index or `FOR UPDATE`,
  never a read-then-write in Rust.
- **Staff actions** check rank and write the audit log inside the same transaction.
- **Uploads** are decoded with limits set first, re-encoded, and stripped of location data.
- **Secrets** live in `.env` and never in git. `gitleaks protect --staged` runs before every
  commit. `auth.json`, `.env` and credentials are never committed.
- **Headers**: the Content Security Policy with a nonce stays enforced outside local; new
  third-party hosts are added to it deliberately, one by one.
- **Licences and law**: artwork is hotlinked with `referrerPolicy="no-referrer"`, never stored.
  No piracy sources, scrapers or unofficial streams. NativePHP plugin code is never read, copied
  or published (koma-mobile's `vendor/` and `nativephp/` stay out of git).
- **Privacy**: the owner's name, email and project details never go into web searches or requests
  to outside services.

## 3. Edge cases and fallbacks

Builders answer every line that applies before calling a feature done, and Fable checks the
answers. Write the non-obvious answers into the feature's docs chapter.

| Ask | The usual answer |
|---|---|
| Nothing there yet? | A real empty state that says what to do next |
| First visit, signed out, unverified, suspended, banned? | Each sees what policy allows, nothing more |
| Author deleted, removed by staff, blocked or muted? | Their content disappears or shows a placeholder; counts stay exact |
| Two requests at once, or the same one twice? | One wins atomically; a double tap doesn't double the write |
| End of a list, or the cursor row deleted? | Keyset cursors keep working; "no more" is a state, not an error |
| Very long, very large or unusual input? | Capped and validated; CJK, emoji and right-to-left text render |
| Time zones? | Stored in UTC; birthdays and airing days in Japan time, shown in the fan's |
| An outside service slow or down (catalogue, artwork, YouTube)? | A timeout, then a drawn fallback or a plain link; the page still works |
| Rate limited? | `429` with `Retry-After`; the website says so, the app waits and retries |
| Token expired in the app? | Back to sign-in, keeping any draft |
| No network, or a slow one, in the app? | The last loaded screen stays, with a clear retry; writes never vanish silently |
| Old app, new API? | Still works, because v1 only grows |
| An owner decision still pending? | The safe default is applied and listed in the roadmap |
| Reduced motion, screen readers, keyboard, larger text, light and dark? | All work |

## 4. Code

- **Read before writing.** Match sibling files (see `AGENTS.md`). Find framework APIs in the
  version-matched docs (`.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh`); never
  guess them from Laravel PHP. NativePHP APIs come from nativephp.com.
- **Rust**: idiomatic, short functions, clear domain names, no speculative layers. Comments only
  for a non-obvious why. `cargo fmt`, and clippy with every warning treated as an error.
- **TypeScript**: strict, `vp check` clean, no `any`. **PHP** (koma-mobile): Pint, typed
  properties and returns, PHP 8.4 floor with 8.5 checked.
- **Data**: forward-only SQL migrations through `scripts/db.sh` (role `koma_owner`). Lists use
  keyset cursors, never offsets. Every list query has its index and a benchmark with a budget in
  `benchmarks/`.
- **No UI, admin, animation, chart or player kits, and no pusher-js.** Small single-purpose
  crates and packages only, each one justified in its commit message.
- **Motion** honours `prefers-reduced-motion` and the in-app setting; the app honours the phone's.
- **Brand**: colours, fonts and radii come from tokens, never literal values in components.
  `design/tokens.json` changes first; `tests/design_tokens.rs` keeps the website's CSS in step.
  The experience is native to each platform (chapter 03).
- **Tests** are HTTP feature tests of behaviour, with fakes for mail, queues and time. A bug fix
  comes with the test that would have caught it.

## 5. Dependencies

- Everything stays on the newest stable release: Rust crates, npm packages, Composer packages,
  Node (newest major), PHP (8.4 floor, 8.5 checked), PostgreSQL 18.
- **Muryōkūsho** reports what's behind (`muryokusho overview`, the nightly deps job). Update when it
  shows anything behind, in one commit per repository, with every check passing.
- A **major** update means reading its changelog and migrating to the new API in the same commit,
  not silencing deprecations.
- An **advisory** blocks every release until it's fixed. If the fix is to stay on an older
  version, that **hold** is listed with its reason in the roadmap and lifted when a fixed release
  exists.
- Lockfiles are committed. No `npx` of an unknown package.

## 6. How work flows

- **Fable plans and reviews; Opus builds.** Fable reviews at four gates, below. Builders don't
  wait for Fable to find what the checklist above already asks.
- **Checks before every commit.** koma: `cargo fmt`, `cargo clippy --all-targets`, `cargo test`,
  `npx vp check`, `npm run types:check`, `npm run build`. koma-mobile: `vendor/bin/pint`,
  `php artisan test`.
- **Commits**: one per finished piece, a message that explains why, ending with the
  `Co-Authored-By` line. Never commit to main from a track; the coordinator merges.
- **Parallel copies** (Herd workspaces) each build in their own directory, or one copy's tests
  can run another copy's code. Give every long-lived checkout a git-ignored
  `.cargo/config.local.toml` containing `[build]` and `build-dir = "{workspace-root}/target/build"`,
  then check that cargo's `Running` lines point inside that checkout.
- **Usage is budgeted.** Agent sessions share one 5-hour usage limit, so spread the work across
  it:
  - At most two builder sessions run at once, plus the coordinator, at medium effort. Fable gates
    keep their depth.
  - Every step re-reads a session's whole context. Once a session passes about half its window,
    finish the piece, then continue in a fresh session with a short brief.
  - Keep tool output small. Pipe tests, builds and logs through `tail` or `grep`, and never print
    a whole file or log. Use filtered tests while iterating; run the full suite once before
    reporting.
  - Screenshots only of finished pages. Benchmarks only when a list query changes. One Fable run
    per gate.
- **Muryōkūsho is the only CI** (GitHub Actions is off). It tests every push. Never re-run its
  steps by hand; read failures with `muryokusho log <repo>`.
- **Deploys and store releases happen only after the owner says so.**
- **Screenshots**: every changed page, at desktop and phone width, tested in Chrome.

### Fable's gates

| Gate | When | What Fable checks |
|---|---|---|
| Plan | Before an area starts | The design, the security model, and answers to every edge case and fallback in section 3 |
| Track | Before a branch is merged | `git diff main...branch` in both repositories: security, then correctness, then edge cases |
| Merge | After each merge into main | How the pieces meet: cross-track hooks wired (blocks, notifications, realtime), parity rows, API consistency |
| Release | Before any deploy or store release | The whole product against this rulebook, the scanners' reports and the parity table |

Each gate writes its findings to `reports/Fable <gate> <area>.md` (local only). Findings are fixed
before the next step; any left open are listed in the roadmap with the reason.

## 7. Where things are tracked

| What | Where |
|---|---|
| Every area of the product, its status, Fable gates, owner decisions and holds | [`roadmap.md`](roadmap.md) |
| Each fan-facing feature on the website, the API and the app | [`parity.md`](parity.md) |
| How each part works, and why | The numbered chapters in [`docs/`](README.md) |
| Scanners and their latest reports | [`security/`](../security/README.md) |
| Speed budgets and results | [`benchmarks/`](../benchmarks/README.md) |
| CI runs, outdated packages, advisories | Muryōkūsho (`muryokusho overview`) |
