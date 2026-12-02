#!/usr/bin/env bash
# Runs a database command as koma_owner, the only role allowed to change the schema.
#
#   scripts/db.sh migrate            apply new migrations
#   scripts/db.sh migrate:fresh      drop everything and migrate again
#   scripts/db.sh db:seed            run the default seeder
#
# The running app connects as koma_app (DATABASE_URL), which can't create or alter tables.
# A real environment variable beats .env, so we only swap DATABASE_URL for this one command...
set -euo pipefail

cd "$(dirname "$0")/.."

owner_url="$(grep -E '^DATABASE_OWNER_URL=' .env | tail -1 | cut -d= -f2-)"
if [[ -z "$owner_url" ]]; then
    echo "DATABASE_OWNER_URL is missing from .env. Run scripts/setup-postgres.sh first." >&2
    exit 1
fi

if command -v laravel >/dev/null && laravel --version 2>/dev/null | grep -q '^Laravel CLI'; then
    DATABASE_URL="$owner_url" exec laravel "$@"
fi

DATABASE_URL="$owner_url" exec cargo run --quiet -- "$@"
