#!/usr/bin/env bash
# Times two developer loops with hyperfine, which runs a command several times and
# reports the mean, spread and range:
#
#   1. an incremental release build after touching one source file
#   2. seeding the dev database, once `koma:seed` exists
#
#   benchmarks/hyperfine.sh            (RUNS=10 benchmarks/hyperfine.sh for more runs)
#
# Results go to benchmarks/results/<YYYY-MM-DD>-hyperfine/ as JSON and markdown.
# Note: the seed step replaces the data in your dev database, every run.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/benchmarks/results/$(date +%F)-hyperfine"
RUNS="${RUNS:-5}"
SEED_COMMAND="scripts/db.sh koma:seed --profile dev"

command -v hyperfine >/dev/null || { echo "hyperfine is not installed: brew install hyperfine" >&2; exit 1; }
cd "$ROOT"
mkdir -p "$OUT"

# Touching src/lib.rs changes no code, but cargo sees a newer file and recompiles the
# app crate and relinks the binary: the wait after you edit a handler. The warm-up run
# makes sure dependencies are already built, so we time only that.
hyperfine --warmup 1 --runs "$RUNS" \
    --prepare 'touch src/lib.rs' \
    --export-json "$OUT/build.json" --export-markdown "$OUT/build.md" \
    'cargo build --release'

# The seeder arrives in a later milestone; until then, say so instead of failing.
if ! target/release/koma list 2>/dev/null | grep -q 'koma:seed'; then
    echo "skipped: seed timing ('koma:seed' doesn't exist yet)"
    exit 0
fi
hyperfine --warmup 1 --runs 3 \
    --export-json "$OUT/seed.json" --export-markdown "$OUT/seed.md" \
    "$SEED_COMMAND"
