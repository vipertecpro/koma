#!/usr/bin/env bash
# Creates Koma's database and its three roles, then points .env and .env.testing at them.
#
#   koma_owner  owns the schema and runs migrations and seeders
#   koma_app    what the running app connects as: read and write rows, nothing else
#   koma_test   may create databases, because each test gets its own copy (koma_test_1, _2, ...)
#
# Safe to run again: existing roles keep their passwords unless you pass --reset-passwords.
# Needs a Postgres superuser; by default your own login on 127.0.0.1 (Homebrew's default).
set -euo pipefail

cd "$(dirname "$0")/.."

PGHOST="${PGHOST:-127.0.0.1}"
PGPORT="${PGPORT:-5432}"
SUPERUSER="${PGSUPERUSER:-$USER}"
DB="${KOMA_DB:-koma}"
RESET=0
[[ "${1:-}" == "--reset-passwords" ]] && RESET=1

psql_super() { psql -h "$PGHOST" -p "$PGPORT" -U "$SUPERUSER" -d postgres -v ON_ERROR_STOP=1 -qAt "$@"; }
psql_db() { psql -h "$PGHOST" -p "$PGPORT" -U "$SUPERUSER" -d "$DB" -v ON_ERROR_STOP=1 -qAt "$@"; }
new_password() { openssl rand -hex 20; }

# Reads KEY's value from a dotenv file, empty when missing.
env_value() { [[ -f "$1" ]] && grep -E "^$2=" "$1" | tail -1 | cut -d= -f2- || true; }

# Sets KEY=value in a dotenv file, replacing an existing line or appending one.
env_set() {
    local file="$1" key="$2" value="$3"
    touch "$file"
    if grep -qE "^$key=" "$file"; then
        local tmp; tmp="$(mktemp)"
        awk -v k="$key" -v v="$value" 'BEGIN{FS=OFS="="} $1==k {print k"="v; next} {print}' "$file" >"$tmp"
        mv "$tmp" "$file"
    else
        printf '%s=%s\n' "$key" "$value" >>"$file"
    fi
}

# Returns the role's current password from .env when we already set one, otherwise a new one.
password_for() {
    local role="$1" url
    url="$(env_value .env "$2")"
    if [[ $RESET -eq 0 && -n "$url" && "$url" == *"://$role:"* ]]; then
        sed -E "s#.*://$role:([^@]+)@.*#\1#" <<<"$url"
    else
        new_password
    fi
}

ensure_role() {
    local role="$1" password="$2" extra="$3"
    if [[ "$(psql_super -c "select 1 from pg_roles where rolname = '$role'")" == "1" ]]; then
        psql_super -c "alter role $role with login password '$password' $extra"
    else
        psql_super -c "create role $role with login password '$password' $extra"
    fi
}

OWNER_PW="$(password_for koma_owner DATABASE_OWNER_URL)"
APP_PW="$(password_for koma_app DATABASE_URL)"
TEST_PW="$(env_value .env.testing DATABASE_URL | sed -nE 's#.*://koma_test:([^@]+)@.*#\1#p')"
[[ $RESET -eq 1 || -z "$TEST_PW" ]] && TEST_PW="$(new_password)"

ensure_role koma_owner "$OWNER_PW" ""
ensure_role koma_app "$APP_PW" "connection limit 100"
ensure_role koma_test "$TEST_PW" "createdb"

if [[ "$(psql_super -c "select 1 from pg_database where datname = '$DB'")" != "1" ]]; then
    psql_super -c "create database $DB owner koma_owner"
fi

# The app may read and write rows but never change the schema...
psql_db <<SQL
revoke all on database $DB from public;
grant connect, temporary on database $DB to koma_app;
grant usage on schema public to koma_app;
grant select, insert, update, delete on all tables in schema public to koma_app;
grant usage, select on all sequences in schema public to koma_app;
alter default privileges for role koma_owner in schema public grant select, insert, update, delete on tables to koma_app;
alter default privileges for role koma_owner in schema public grant usage, select on sequences to koma_app;
create extension if not exists pg_trgm;
create extension if not exists citext;
create extension if not exists unaccent;
SQL

# Test copies are created from template1, so the same extensions exist in every test database...
psql -h "$PGHOST" -p "$PGPORT" -U "$SUPERUSER" -d template1 -v ON_ERROR_STOP=1 -qAt \
    -c "create extension if not exists pg_trgm; create extension if not exists citext; create extension if not exists unaccent;"

[[ -f .env ]] || cp .env.example .env
env_set .env DB_CONNECTION postgres
env_set .env DATABASE_URL "postgres://koma_app:$APP_PW@$PGHOST:$PGPORT/$DB"
env_set .env DATABASE_OWNER_URL "postgres://koma_owner:$OWNER_PW@$PGHOST:$PGPORT/$DB"

if [[ ! -f .env.testing ]]; then
    cp .env .env.testing
    env_set .env.testing APP_ENV testing
fi
env_set .env.testing DATABASE_URL "postgres://koma_test:$TEST_PW@$PGHOST:$PGPORT/koma_test"
env_set .env.testing DATABASE_OWNER_URL "postgres://koma_test:$TEST_PW@$PGHOST:$PGPORT/koma_test"

echo "Database '$DB' is ready."
echo "  app:        koma_app   (DATABASE_URL in .env)"
echo "  migrations: koma_owner (DATABASE_OWNER_URL in .env, used by scripts/db.sh)"
echo "  tests:      koma_test  (DATABASE_URL in .env.testing, creates koma_test_N copies)"
