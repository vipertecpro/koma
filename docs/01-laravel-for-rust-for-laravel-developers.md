# Laravel for Rust, for Laravel developers

If you know Laravel for PHP, most of Koma will feel familiar: routes, handlers that look like
controllers, models with factories, migrations, Inertia pages. This chapter maps the two, then lists
the differences that caught us out.

Laravel for Rust ships its documentation inside the crate, matched to the installed version. Find it
with `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh` and trust it over anything you
remember from PHP.

## The map

| Laravel for PHP | Laravel for Rust | In Koma |
|---|---|---|
| `laravel new app` | `laravel new app --rust` (Herd's Laravel CLI) | the first commit |
| `php artisan serve` | `laravel dev` (server, queue worker and Vite with hot reload) | Herd runs it for you |
| `php artisan <command>` | `laravel <command>` in development, `./koma <command>` in production | `scripts/db.sh migrate` |
| `routes/web.php` | `src/routes/web.rs` | `route.get("/", landing::show)` |
| Controllers | Handler functions in `src/http/handlers/` | `landing.rs`, `design.rs`, `api/meta.rs` |
| Middleware | `#[middleware]` functions | `security_headers` |
| Eloquent models | `#[model]` structs | `src/models/user.rs` |
| Factories | `#[factory(User)]` in the model's file | `UserFactory` |
| Migrations (PHP, `up` and `down`) | Rust functions compiled into the binary, forward-only | `database/migrations/` |
| Seeders | `#[seeder]` functions | `database/seeders/` |
| Artisan commands | `#[command("name")]` functions with typed, clap-parsed arguments | `src/console/seed.rs` |
| `.env` | `.env`, but real environment variables win | how `scripts/db.sh` swaps roles |
| Inertia | Inertia v3, `inertia::render("Page", props! { .. })` | `resources/js/pages/` |
| Pest or PHPUnit | `#[laravel::test]` with `app.get(..)` and fakes | `tests/` |

## A handler

```rust
// src/http/handlers/landing.rs
pub async fn show() -> laravel::Result<Page> {
    let fans = fan_count().await?;

    Ok(inertia::render("Landing", props! { fans }))
}
```

The page component's name is checked in tests: `assert_inertia().component("Landing")` fails if
`resources/js/pages/Landing.tsx` doesn't exist.

## Things that differ

- **Migrations are forward-only and compiled in.** There's no `down`. A migration that already ran
  never runs again, so changes go in a new migration (`laravel make:migration add_x_to_y`). Because
  they're compiled, the release binary carries its own schema.
- **Relationships are never lazy-loaded.** Forgetting `.with(..)` is a compile-time or empty-result
  problem, not an N+1 surprise.
- **There's no auth starter kit for Rust yet.** Login, logout, remember-me, password resets and email
  verification exist in the framework, but the pages are yours to build (Koma's milestone 1). Two-step
  sign-in, API tokens and roles are also yours.
- **Generators are few.** `make:migration` exists; models, handlers and tests are written by hand.
- **Real environment variables beat `.env`.** Koma uses this on purpose: the app runs as `koma_app`
  while `scripts/db.sh` runs migrations as `koma_owner` by setting `DATABASE_URL` for one command.
- **Tests get their own database copies.** `refresh_database` creates `koma_test_1`, `koma_test_2`
  and so on, one per test running in parallel, so the test role needs permission to create databases.
- **Seeders run in one transaction.** Perfect for a demo account; for a million rows Koma uses a
  console command with `COPY` instead. See [02-database-roles-and-seeding.md](02-database-roles-and-seeding.md).
- **The session store matters more than the framework.** On the first spike, a page rendered at
  52,774 requests a second with cookie sessions and 2,092 with database sessions, because every
  anonymous visit wrote a row.
- **It's beta (0.x).** Koma pins the version and upgrades in commits of their own.
