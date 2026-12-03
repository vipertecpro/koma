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
[`src/seeding/fans.rs`](../src/seeding/fans.rs)) works differently. It lives in `src/seeding/`
rather than `database/seeders/` because a framework seeder takes no parameters, while this engine
takes a profile, a seed and a worker count. `database/seeders/` keeps only the `db:seed` demo account.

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

On an Apple M5 with a release build, the first version wrote **1,000,000 fans in 7.65 s, 130,645
rows a second**, with every unique index in place.

### Load first, index after

That stopped being true once the tables grew real indexes. In milestone 1 the users table gained
trigram indexes for search, and `follows` got a primary key, a second index and two foreign keys.
Every row `COPY` wrote then meant a random insert into each index and two lookups in `users`.
25 million follows took about 15 minutes, around 28,000 rows a second. Setting the follower counts
took several more minutes, because `followers_count` is indexed: Postgres can't update such a row in
place, so it writes a new entry into *every* index on `users` for each of the million rows.

Postgres's own advice for bulk loads is to drop indexes and foreign keys first and recreate them
afterwards. Building an index once from sorted data is far cheaper than a million random inserts,
and re-adding a foreign key checks every row in a single join.
[`src/seeding/bulk.rs`](../src/seeding/bulk.rs) does it without hard-coding a single
index name:

```rust
bulk::without_indexes(&[("users", Keep::PrimaryKey), ("follows", Keep::Nothing)], async {
    fans::seed_users(total, workers, seed, &password).await?;
    fans::seed_follows(total, per_fan, workers, seed).await
})
.await?;
```

1. It reads each table's definitions from the catalog with `pg_get_indexdef` and
   `pg_get_constraintdef`, so it always rebuilds exactly what the migrations created.
2. It drops foreign keys, then plain indexes, then unique and primary keys. `users` keeps its
   primary key, because other tables' foreign keys point at it.
3. It runs the load. The counter update now touches a table with one index instead of eight.
4. It rebuilds keys, then indexes, then foreign keys, on one connection with
   `maintenance_work_mem = '1GB'` so sorts stay in memory. If a rebuild fails, the error lists the
   statements still to run, so no definition is ever lost.

Two details matter. Empty the tables *before* dropping the keys, because `TRUNCATE ... CASCADE`
finds the tables to empty through their foreign keys. And finish with `VACUUM (ANALYZE)`, so the
benchmarks run against tidy tables with fresh statistics.
[`tests/seeding.rs`](../tests/seeding.rs) checks that every index and key comes back identical.

Here is what it changed on the showcase profile, on an Apple M5 with a release build. Before, the
25 million follows went in at about 28,000 rows a second, roughly 15 minutes, and each of the two
counter updates ran for more than five minutes. Every changed row rewrote all eight `users` indexes,
including the two trigram GIN indexes, because an update that changes an indexed column can't be a
HOT update.

| Step | Rows | Time |
|---|---:|---:|
| Fans | 1,000,000 | 9.2 s |
| Follows, counters included | 24,978,765 | 76.0 s (328,801 rows/s) |
| Rebuilding every `users` and `follows` index and key | | 84.7 s |
| The catalogue, 3,000 series and 37,813 episodes | | 0.2 s |
| Watchlist entries | 20,021,894 | 39.5 s (507,017 rows/s) |
| Rebuilding the watchlist keys and indexes | | 52.0 s |
| **The whole showcase seed** | **about 46 million** | **4 min 30 s** |

The seeder never used more than 311 MB of memory. The rebuild isn't free, but it sorts each index
once instead of updating it 25 million times.

## Counting a million rows cheaply

The landing page shows how many fans have joined. `count(*)` on a million rows costs tens of
milliseconds on every visit. Postgres keeps an estimate in `pg_class.reltuples` that `ANALYZE`
refreshes, and reading it is free:

```sql
SELECT reltuples::bigint FROM pg_class WHERE oid = 'users'::regclass
```

[`landing.rs`](../src/http/handlers/landing.rs) uses the estimate once it's above 10,000, and an
exact count below that, where it's cheap.
