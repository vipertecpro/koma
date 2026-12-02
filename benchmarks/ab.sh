#!/usr/bin/env bash
# The classic ApacheBench run, for anyone coming from PHP: the same command you may
# have pointed at php-fpm or Octane, pointed at Koma's release build.
#
#   benchmarks/serve.sh      # terminal 1: the release server on :8090
#   benchmarks/ab.sh         # terminal 2
#
# Override with BASE_URL, REQUESTS and CONCURRENCY. Output is also saved to
# benchmarks/results/<YYYY-MM-DD>-ab/.
#
# ab is a single thread speaking HTTP/1.0, so against a fast server it measures ab as
# much as the app. It's here to compare with numbers you already know; run.sh (oha) is
# what we track over time.
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8090}"
REQUESTS="${REQUESTS:-20000}"
CONCURRENCY="${CONCURRENCY:-50}"
OUT="$(cd "$(dirname "$0")" && pwd)/results/$(date +%F)-ab"

if ! curl -fsS -o /dev/null "$BASE_URL/up"; then
    echo "Nothing healthy at $BASE_URL. Start the server first: benchmarks/serve.sh" >&2
    exit 1
fi
mkdir -p "$OUT"

# -k keeps connections open between requests (keep-alive), as browsers and proxies do.
ab -k -n "$REQUESTS" -c "$CONCURRENCY" "$BASE_URL/up" | tee "$OUT/up.txt"
ab -k -n "$REQUESTS" -c "$CONCURRENCY" "$BASE_URL/" | tee "$OUT/landing.txt"
