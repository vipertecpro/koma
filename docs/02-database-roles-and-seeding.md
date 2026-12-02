# Database roles and seeding at scale

## Three roles

Most tutorials connect an app to its database as a superuser. Then a single SQL injection can drop
every table. Koma splits the powers across three roles, created by
[`scripts/setup-postgres.sh`](../scripts/setup-postgres.sh):

```sql
create role koma_owner with login password '…';
create role koma_app   with login password '…' connection limit 100;
create role koma_test  with login password '…' createdb;
create database koma owner koma_owner;

revoke all on database koma from public;
grant connect, temporary on database koma to koma_app;
grant usage on schema public to koma_app;
alter default privileges for role koma_owner in schema public
    grant select, insert, update, delete on tables to koma_app;
alter default privileges for role koma_owner in schema public
    grant usage, select on sequences to koma_app;
```

- **`koma_owner`** owns the database, so it can create and alter tables. Only migrations and seeders
  use it, through [`scripts/db.sh`](../scripts/db.sh).
- **`koma_app`** is what the running app connects as. The `alter default privileges` lines mean
  every table the owner creates later is automatically readable and writable by the app, but the app
  can never create, alter or drop anything.
- **`koma_test`** may create databases, because each parallel test gets its own copy.

`scripts/db.sh` works because a real environment variable beats `.env`:

```bash
DATABASE_URL="$DATABASE_OWNER_URL" laravel migrate
```

The script also installs `pg_trgm`, `citext` and `unaccent` into the database and into `template1`,
so test copies have them too. They'll be needed for search later.

## The seeding engine

Factories insert one row per query. That's right for tests and far too slow for a million fans.
`koma:seed` ([`src/console/seed.rs`](../src/console/seed.rs) and
[`database/seeders/fans.rs`](../database/seeders/fans.rs)) works differently:

1. **Hash the password once.** Every seeded fan shares one bcrypt hash. Cost 12 takes a fraction of
   a second; a million of them would take days.
2. **Split the ids.** `slices(1_000_000, 8)` gives eight contiguous ranges, one per connection.
3. **Give each worker its own random stream.** A tiny SplitMix64 generator, seeded with
   `seed ^ worker * constant`, so a worker's rows don't depend on how fast the others run. The same
   seed always produces the same rows on every machine, which keeps benchmarks comparable.
4. **Build rows as `COPY` text**: tab-separated columns, `\N` for null, 50,000 rows per batch, so
   memory stays flat however many rows you ask for.
5. **Stream them with `COPY users (...) FROM STDIN`** on a native SQLx connection
   (`connection.acquire()` then `copy_in_raw`). Laravel for Rust re-exports SQLx as
   `laravel::db::sqlx` for exactly this kind of escape hatch.
6. **Fix up afterwards**: move the id sequence past the highest id, then `ANALYZE users` so the
   planner, and the landing page's counter, know how many rows there are.

```bash
scripts/db.sh koma:seed                       # 2,000 fans
scripts/db.sh koma:seed --profile showcase    # 1,000,000 fans
scripts/db.sh koma:seed --users 250000 --workers 4 --seed 7
```

On an Apple M5 with a release build: **1,000,000 fans in 7.65 s, 130,645 rows a second**, with
every unique index in place. Later milestones load hundreds of millions of rows; they'll drop
secondary indexes during the load and rebuild them afterwards.

## Counting a million rows cheaply

The landing page shows how many fans have joined. `count(*)` on a million rows costs tens of
milliseconds on every visit. Postgres keeps an estimate in `pg_class.reltuples` that `ANALYZE`
refreshes, and reading it is free:

```sql
SELECT reltuples::bigint FROM pg_class WHERE oid = 'users'::regclass
```

[`landing.rs`](../src/http/handlers/landing.rs) uses the estimate once it's above 10,000, and an
exact count below that, where it's cheap.
