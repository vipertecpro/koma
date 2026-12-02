#!/usr/bin/env bash
# Serves the release build on the benchmark port in the foreground, with the same
# settings run.sh uses, for tools that need a running server: ab.sh, k6, or curl.
#
#   benchmarks/serve.sh                              build, then serve on :8090
#   benchmarks/serve.sh --no-build --session-driver database --port 8091
#
# Ctrl+C stops it.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=lib.sh
source "$ROOT/benchmarks/lib.sh"

BUILD=1
while [ $# -gt 0 ]; do
    case "$1" in
        --session-driver) SESSION_DRIVER="${2:?--session-driver needs a value}"; shift ;;
        --port) PORT="${2:?--port needs a value}"; shift ;;
        --no-build) BUILD=0 ;;
        *) die "unknown option: $1 (use --session-driver NAME, --port N, --no-build)" ;;
    esac
    shift
done

require curl lsof
if [ "$BUILD" = 1 ]; then build_release; fi
[ -x "$BIN" ] || die "no binary at $BIN; run without --no-build"

trap stop_server EXIT
trap 'exit 130' INT TERM

echo "==> Server environment:"
effective_env | sed 's/^/    /'
start_server /dev/stdout
wait_for_up /dev/stdout
echo "==> Ready at $(base_url). Ctrl+C to stop."
wait "$SERVER_PID"
