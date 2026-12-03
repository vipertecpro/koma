#!/usr/bin/env bash
# Benchmarks Koma's release build with oha and keeps every number it measured.
#
#   benchmarks/run.sh                                   every scenario in scenarios.txt
#   benchmarks/run.sh --only up,meta                    a subset
#   benchmarks/run.sh --session-driver database --no-build
#
# For each scenario it checks the route answers as expected, warms up, runs oha RUNS
# times and reports the median req/s, p50, p95 and p99, plus the server's memory.
# Results go to benchmarks/results/<YYYY-MM-DD>-<scenario set>/. See benchmarks/README.md.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HERE="$ROOT/benchmarks"
# shellcheck source=lib.sh
source "$HERE/lib.sh"

DURATION="10s"
CONNECTIONS=50
RUNS=3
WARMUP="3s"
ONLY=""
BUILD=1
TODAY="$(date +%F)"

# jq helpers: round to 1 or 2 decimals, and the median of an array of numbers.
JQ_DEFS='
def r1: . * 10 | round / 10;
def r2: . * 100 | round / 100;
def median: sort | if length % 2 == 1 then .[length / 2 | floor]
                   else (.[length / 2 - 1] + .[length / 2]) / 2 end;
'

# Turns one oha JSON report into the numbers we keep. oha reports latency in seconds.
RUN_METRICS='{
    rps: .summary.requestsPerSec,
    p50_ms: ((.latencyPercentiles.p50 // 0) * 1000),
    p95_ms: ((.latencyPercentiles.p95 // 0) * 1000),
    p99_ms: ((.latencyPercentiles.p99 // 0) * 1000),
    statuses: .statusCodeDistribution,
    errors: ([.errorDistribution[]] | add // 0)
}'

usage() {
    cat <<EOF
Usage: benchmarks/run.sh [options]

  --only NAMES            comma-separated scenario names from scenarios.txt (default: all)
  --session-driver NAME   cookie, database, redis, file or memory (default: $SESSION_DRIVER)
  --duration TIME         length of each measured run, in oha's syntax (default: $DURATION)
  --connections N         concurrent connections (default: $CONNECTIONS)
  --runs N                measured runs per scenario; the median is reported (default: $RUNS)
  --warmup TIME           warm-up before each scenario's runs (default: $WARMUP)
  --port N                port for the benchmark server (default: $PORT)
  --no-build              use the existing target/release/koma instead of building
EOF
}

parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            --only) ONLY="${2:?--only needs a value}"; shift ;;
            --session-driver) SESSION_DRIVER="${2:?--session-driver needs a value}"; shift ;;
            --duration) DURATION="${2:?--duration needs a value}"; shift ;;
            --connections) CONNECTIONS="${2:?--connections needs a value}"; shift ;;
            --runs) RUNS="${2:?--runs needs a value}"; shift ;;
            --warmup) WARMUP="${2:?--warmup needs a value}"; shift ;;
            --port) PORT="${2:?--port needs a value}"; shift ;;
            --no-build) BUILD=0 ;;
            -h | --help) usage; exit 0 ;;
            *) usage >&2; die "unknown option: $1" ;;
        esac
        shift
    done
}

# The invented and the imported catalogues have different slugs, so scenarios say
# {series} (the most-watched series) and {character} (its lead) and we look them up.
# {post} is the newest open post, {busy_series}/{busy_episode} the episode fans have
# posted about most, and {busy_post} the open post with the most comments, so each
# discussion is measured at its fullest.
resolve_path() {
    local path="$1" url series character post busy busy_post demo mid_post busy_fan busy_tag busy_inbox event
    local series_word series_typo
    if [[ "$path" != *"{"* ]]; then
        echo "$path"
        return
    fi
    url="$(sed -nE 's/^DATABASE_URL="?([^"]*)"?$/\1/p' "$ROOT/.env")"
    # track D: {demo_id} is demo@koma.test's id and {demo_conversation} the conversation they
    # have the most messages in, for signed-in scenarios.
    demo="$(psql "$url" -Atc "SELECT id FROM users WHERE email = 'demo@koma.test'")"
    path="${path//\{demo_id\}/${demo:-0}}"
    path="${path//\{demo_conversation\}/$(psql "$url" -Atc "SELECT c.id FROM conversation_members m \
        JOIN conversations c ON c.id = m.conversation_id WHERE m.user_id = ${demo:-0} AND m.status = 'active' \
        ORDER BY c.messages_count DESC, c.id LIMIT 1" 2>/dev/null || true)}"
    series="$(psql "$url" -Atc "SELECT slug FROM series ORDER BY watchers_count DESC, id LIMIT 1")"
    character="$(psql "$url" -Atc "SELECT c.slug FROM character_series cs \
        JOIN characters c ON c.id = cs.character_id WHERE cs.series_id = \
        (SELECT id FROM series ORDER BY watchers_count DESC, id LIMIT 1) ORDER BY cs.position LIMIT 1")"
    post="$(psql "$url" -Atc "SELECT id FROM posts WHERE removed_at IS NULL AND NOT spoiler ORDER BY id DESC LIMIT 1")"
    busy="$(psql "$url" -Atc "SELECT s.slug || ' ' || p.episode_number FROM posts p JOIN series s ON s.id = p.series_id \
        WHERE p.removed_at IS NULL AND p.episode_number IS NOT NULL \
        GROUP BY s.slug, p.episode_number ORDER BY count(*) DESC, s.slug LIMIT 1")"
    busy_post="$(psql "$url" -Atc "SELECT id FROM posts WHERE removed_at IS NULL AND NOT spoiler \
        ORDER BY comments_count DESC, id LIMIT 1")"
    # Track A: {mid_post} is the median live post (a cursor halfway down a feed) and {busy_fan}
    # the email of the fan whose feed reads the most rows (follows plus non-dropped series).
    mid_post="$(psql "$url" -Atc "SELECT id FROM posts WHERE removed_at IS NULL ORDER BY id \
        OFFSET (SELECT count(*) / 2 FROM posts WHERE removed_at IS NULL) LIMIT 1")"
    busy_fan="$(psql "$url" -Atc "SELECT u.email FROM users u WHERE u.banned_at IS NULL ORDER BY u.following_count + \
        (SELECT count(*) FROM watchlist_entries w WHERE w.user_id = u.id AND w.status <> 'dropped') DESC, u.id LIMIT 1")"
    # Track A: {busy_tag} is the most used visible tag that needs no escaping in a URL.
    busy_tag="$(psql "$url" -Atc "SELECT name FROM hashtags WHERE hidden_at IS NULL AND name ~ '^[a-z0-9_]+$' \
        ORDER BY posts_count DESC, name LIMIT 1")"
    # Track A: {busy_inbox} is the email of the fan with the most notification groups.
    busy_inbox="$(psql "$url" -Atc "SELECT u.email FROM notifications n JOIN users u ON u.id = n.user_id \
        WHERE u.banned_at IS NULL GROUP BY u.id, u.email ORDER BY count(*) DESC, u.id LIMIT 1")"
    # Track A: {series_word} is the first word of the most-watched series' slug, and
    # {series_typo} the same word with its second letter dropped, which only the trigram path finds.
    series_word="${series%%-*}"
    series_typo="${series_word:0:1}${series_word:2}"
    path="${path//\{series_word\}/$series_word}"
    path="${path//\{series_typo\}/$series_typo}"
    path="${path//\{busy_inbox\}/${busy_inbox:-none}}"
    path="${path//\{busy_tag\}/${busy_tag:-none}}"
    path="${path//\{mid_post\}/${mid_post:-0}}"
    path="${path//\{busy_fan\}/${busy_fan:-none}}"
    # Track C (community): the most-answered event a guest can open.
    event="$(psql "$url" -Atc "SELECT e.id FROM events e JOIN users u ON u.id = e.user_id \
        LEFT JOIN clubs c ON c.id = e.club_id LEFT JOIN pages p ON p.id = e.page_id \
        WHERE e.suspended_at IS NULL AND e.cancelled_at IS NULL AND e.ends_at > now() AT TIME ZONE 'UTC' \
          AND u.banned_at IS NULL AND (c.id IS NULL OR (c.visibility = 'public' AND c.suspended_at IS NULL)) \
          AND (p.id IS NULL OR p.suspended_at IS NULL) ORDER BY e.going_count DESC, e.id LIMIT 1")"
    path="${path//\{event\}/${event:-0}}"
    path="${path//\{series\}/$series}"
    path="${path//\{character\}/${character:-none}}"
    path="${path//\{post\}/${post:-0}}"
    path="${path//\{busy_post\}/${busy_post:-0}}"
    # Track B (safety): {reported_post} is the post with the most open reports, the Proof desk's busiest case.
    if [[ "$path" == *"{reported_post}"* ]]; then
        path="${path//\{reported_post\}/$(psql "$url" -Atc "SELECT target_id FROM reports \
            WHERE status = 'open' AND target_type = 'post' GROUP BY target_id ORDER BY count(*) DESC, target_id LIMIT 1")}"
    fi
    # End of track B.
    path="${path//\{busy_series\}/${busy% *}}"
    echo "${path//\{busy_episode\}/${busy##* }}"
}

# Prints "name method path expected [words...]" for each selected scenario, in file order: the
# words after the status (a partial reload, whom to sign in as) with their placeholders resolved.
selected_scenarios() {
    local name method path expect extra word words
    grep -vE '^[[:space:]]*(#|$)' "$HERE/scenarios.txt" | while read -r name method path expect extra; do
        if [ -z "$ONLY" ] || [[ ",$ONLY," == *",$name,"* ]]; then
            words=""
            for word in $extra; do words="$words $(resolve_path "$word")"; done
            echo "$name $method $(resolve_path "$path") $expect$words"
        fi
    done
}

# A signed-in scenario signs in once per run; later scenarios as the same fan reuse the cookie.
session_cookie() {
    local file="$WORK/session-${1//[^a-zA-Z0-9]/_}"
    [ -s "$file" ] || sign_in "$1" >"$file"
    cat "$file"
}

check_only() {
    local name
    for name in ${ONLY//,/ }; do
        grep -qE "^$name[[:space:]]" "$HERE/scenarios.txt" || die "no scenario named '$name' in scenarios.txt"
    done
}

# results/<date>-<set>, with -2, -3... appended so a second run never overwrites the first.
results_dir() {
    local base="$HERE/results/$TODAY-$SET" dir n=2
    dir="$base"
    while [ -e "$dir" ]; do
        dir="$base-$n"
        n=$((n + 1))
    done
    echo "$dir"
}

laravel_rust_version() {
    awk '$0 == "name = \"laravel-rust\"" { getline; gsub(/version = |"/, ""); print }' "$ROOT/Cargo.lock"
}

uncommitted_changes() {
    if [ -n "$(git -C "$ROOT" status --porcelain 2>/dev/null)" ]; then echo true; else echo false; fi
}

# The machine and toolchain, recorded with every result: numbers from a laptop on
# battery with a build running next to it aren't comparable with a quiet desktop's.
machine_json() {
    jq -n \
        --arg chip "$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m)" \
        --argjson cores "$(sysctl -n hw.ncpu)" \
        --argjson performance_cores "$(sysctl -n hw.perflevel0.physicalcpu 2>/dev/null || echo 0)" \
        --argjson efficiency_cores "$(sysctl -n hw.perflevel1.physicalcpu 2>/dev/null || echo 0)" \
        --argjson memory_gb "$(($(sysctl -n hw.memsize) / 1024 / 1024 / 1024))" \
        --arg macos "$(sw_vers -productVersion) ($(sw_vers -buildVersion))" \
        --arg power "$(pmset -g batt 2>/dev/null | sed -nE "1s/.*'(.*)'.*/\1/p")" \
        --arg load_average "$(sysctl -n vm.loadavg | tr -d '{}' | xargs)" \
        --arg rustc "$(cd "$ROOT" && rustc --version)" \
        --arg laravel_rust "$(laravel_rust_version)" \
        --arg oha "$(oha --version)" \
        --arg git_commit "$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo none)" \
        --argjson uncommitted_changes "$(uncommitted_changes)" \
        --arg binary_built_at "$(stat -f '%Sm' -t '%Y-%m-%dT%H:%M:%S' "$BIN")" \
        '$ARGS.named'
}

env_json() {
    jq -R -n '[inputs | capture("^(?<k>[^=]+)=(?<v>.*)$") | {(.k): .v}] | add' "$OUT/env.txt"
}

# oha_run METHOD PATH DURATION [OHA OPTIONS...]
# -w waits for requests still in flight when time is up, so none count as errors.
oha_run() {
    local method="$1" path="$2" duration="$3"
    shift 3
    oha --no-tui -w -z "$duration" -c "$CONNECTIONS" -m "$method" "$@" "$(base_url)$path"
}

skipped_json() {
    jq -n -c --arg name "$1" --arg method "$2" --arg path "$3" --argjson expect "$4" --arg reason "$5" --arg as "$6" \
        '{name: $name, method: $method, path: $path, expected_status: $expect, as: (if $as == "" then null else $as end),
          status: "skipped", reason: $reason}'
}

# Folds the runs of one scenario (one JSON object per line) into its summary entry.
measured_json() {
    jq -s -c "$JQ_DEFS"'{
        name: $name, method: $method, path: $path, expected_status: $expect,
        as: (if $as == "" then null else $as end), status: "measured",
        median: {
            rps: (map(.rps) | median),
            p50_ms: (map(.p50_ms) | median),
            p95_ms: (map(.p95_ms) | median),
            p99_ms: (map(.p99_ms) | median)
        },
        unexpected_responses: ([.[].statuses | to_entries[] | select(.key != ($expect | tostring)) | .value] | add // 0),
        errors: (map(.errors) | add),
        peak_rss_kb: $peak,
        runs: .,
        raw: [range(1; length + 1) | "raw/\($name)-run\(.).json"]
    }' --arg name "$1" --arg method "$2" --arg path "$3" --argjson expect "$4" --argjson peak "$5" --arg as "$7" "$6"
}

measure_scenario() {
    local name="$1" method="$2" path="$3" expect="$4" status i raw runs="$WORK/$1.runs"
    local shown="$path" line word partial="" email="" cookie
    local -a headers=() session=()
    shift 4
    # The words after the status, in any order: "Component:prop" for a partial reload, and whom to
    # sign in as, written "as=EMAIL", "as:EMAIL" or just the email. "-" is an empty column.
    for word in "$@"; do
        case "$word" in
            -) ;;
            as=* | as:*) email="${word:3}" ;;
            *@*) email="$word" ;;
            *:*) partial="$word" ;;
        esac
    done
    if [ -n "$email" ]; then
        cookie="$(session_cookie "$email")"
        if [ -z "$cookie" ]; then
            echo "==> $name: $method $path as $email"
            echo "    skipped: couldn't sign in as $email"
            skipped_json "$name" "$method" "$path as $email" "$expect" "couldn't sign in as $email" >>"$WORK/scenarios.jsonl"
            return
        fi
        session=(-H "Cookie: $cookie")
        # Same-origin, as a browser's own page says, so a signed-in POST passes the CSRF check.
        headers+=("${session[@]}" -H "Sec-Fetch-Site: same-origin")
    fi
    # A POST's query string goes as its form body.
    if [ "$method" = POST ] && [[ "$path" == *"?"* ]]; then
        headers+=(-d "${path#*\?}" -H "Content-Type: application/x-www-form-urlencoded")
        path="${path%%\?*}"
        shown="$path"
    fi
    if [ -n "$partial" ]; then
        shown="$path (only ${partial#*:})"
        while IFS= read -r line; do headers+=("$line"); done < <(inertia_headers "$path" "$partial" ${session[@]+"${session[@]}"})
    fi
    if [ -n "$email" ]; then shown="$shown as $email"; fi
    echo "==> $name: $method $shown"

    status="$(http_status "$path" "$method" ${headers[@]+"${headers[@]}"})"
    if [ "$status" != "$expect" ]; then
        echo "    skipped: answered $status, expected $expect"
        skipped_json "$name" "$method" "$shown" "$expect" "answered $status, expected $expect" "$as" >>"$WORK/scenarios.jsonl"
        return
    fi

    echo "    warm-up: $WARMUP"
    oha_run "$method" "$path" "$WARMUP" --output-format quiet ${headers[@]+"${headers[@]}"} >/dev/null

    : >"$runs"
    start_rss_sampler "$WORK/$name.rss"
    for i in $(seq 1 "$RUNS"); do
        raw="$OUT/raw/$name-run$i.json"
        oha_run "$method" "$path" "$DURATION" --output-format json -o "$raw" ${headers[@]+"${headers[@]}"}
        jq -c "$RUN_METRICS" "$raw" >>"$runs"
        tail -1 "$runs" | jq -r "$JQ_DEFS"'"    run '"$i/$RUNS"': \(.rps | round) req/s, p50 \(.p50_ms | r2) ms, p95 \(.p95_ms | r2) ms, p99 \(.p99_ms | r2) ms"'
    done
    stop_rss_sampler

    measured_json "$name" "$method" "$shown" "$expect" "$(peak_rss_kb)" "$runs" "$as" | tee -a "$WORK/scenarios.jsonl" |
        jq -r "$JQ_DEFS"'"    median: \(.median.rps | round) req/s, p50 \(.median.p50_ms | r2) ms, p95 \(.median.p95_ms | r2) ms, p99 \(.median.p99_ms | r2) ms, peak RSS \(.peak_rss_kb / 1024 | r1) MB"'
}

write_summary_json() {
    jq -n \
        --arg date "$(date +%Y-%m-%dT%H:%M:%S%z)" \
        --arg scenario_set "$SET" \
        --argjson machine "$MACHINE" \
        --argjson env "$(env_json)" \
        --arg duration "$DURATION" --argjson connections "$CONNECTIONS" \
        --argjson runs "$RUNS" --arg warmup "$WARMUP" \
        --argjson idle_rss_kb "$IDLE_RSS_KB" \
        --slurpfile scenarios "$WORK/scenarios.jsonl" \
        '{
            date: $date, scenario_set: $scenario_set, machine: $machine, env: $env,
            settings: {tool: "oha", duration: $duration, connections: $connections, runs: $runs,
                       warmup: $warmup, statistic: "median of runs"},
            server: {idle_rss_kb: $idle_rss_kb},
            scenarios: $scenarios
        }' >"$OUT/summary.json"
}

write_summary_md() {
    jq -r "$JQ_DEFS"'
        .machine as $m |
        "# Benchmark: \(.scenario_set), \(.date[0:10])",
        "",
        "- Machine: \($m.chip), \($m.cores) cores (\($m.performance_cores) performance + \($m.efficiency_cores) efficiency), \($m.memory_gb) GB, macOS \($m.macos), \($m.power), load average \($m.load_average) at start",
        "- Build: \($m.rustc), laravel-rust \($m.laravel_rust), commit \($m.git_commit)\(if $m.uncommitted_changes then " plus uncommitted changes" else "" end), binary built \($m.binary_built_at)",
        "- Server: release binary, APP_ENV=\(.env.APP_ENV), SESSION_DRIVER=\(.env.SESSION_DRIVER), frontend assets \(.env.ASSETS)",
        "- Load: \($m.oha), `-z \(.settings.duration) -c \(.settings.connections)`, \(.settings.warmup) warm-up, median of \(.settings.runs) runs",
        "",
        "| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |",
        "|---|---|--:|--:|--:|--:|--:|",
        (.scenarios[] | if .status == "measured" then
            "| \(.name) | `\(.method) \(.path)` | \(.median.rps | round) | \(.median.p50_ms | r2) | \(.median.p95_ms | r2) | \(.median.p99_ms | r2) | \(.peak_rss_kb / 1024 | r1) |"
        else
            "| \(.name) | `\(.method) \(.path)` | skipped: \(.reason) | | | | |"
        end),
        "",
        "Idle RSS after startup: \(.server.idle_rss_kb / 1024 | r1) MB.",
        (.scenarios[] | select(.status == "measured" and (.unexpected_responses + .errors) > 0) |
            "", "Warning: \(.name) had \(.unexpected_responses) responses other than \(.expected_status) and \(.errors) errors; its numbers are not trustworthy.")
    ' "$OUT/summary.json" >"$OUT/summary.md"
}

cleanup() {
    stop_server
    rm -rf "$WORK"
}

warn_about_noise() {
    [ "$(asset_mode)" = built ] ||
        echo "note: frontend assets are '$(asset_mode)'; run 'npm run build' for representative HTML pages"
    jq -e '.power | test("Battery")' <<<"$MACHINE" >/dev/null &&
        echo "note: on battery power; plug in for numbers you can compare with other runs"
    return 0
}

main() {
    parse_args "$@"
    require oha jq curl lsof psql
    check_only
    [ -n "$(selected_scenarios)" ] || die "no scenarios selected"
    SET="${ONLY:-all}"
    SET="${SET//,/+}"

    if [ "$BUILD" = 1 ]; then build_release; fi
    [ -x "$BIN" ] || die "no binary at $BIN; run without --no-build"

    OUT="$(results_dir)"
    WORK="$(mktemp -d)"
    mkdir -p "$OUT/raw"
    trap cleanup EXIT
    trap 'exit 130' INT TERM

    MACHINE="$(machine_json)"
    echo "==> Results: ${OUT#"$ROOT"/}"
    echo "==> Server environment (also in env.txt):"
    effective_env | tee "$OUT/env.txt" | sed 's/^/    /'
    warn_about_noise

    start_server "$OUT/server.log"
    wait_for_up "$OUT/server.log"
    sleep 1
    IDLE_RSS_KB="$(rss_kb "$SERVER_PID")"
    echo "==> Server up on $(base_url), idle RSS $((IDLE_RSS_KB / 1024)) MB"

    local name method path expect extra
    while read -r name method path expect extra; do
        # Word splitting is intended: extra holds the optional partial and as=email words.
        # shellcheck disable=SC2086
        measure_scenario "$name" "$method" "$path" "$expect" $extra </dev/null
    done < <(selected_scenarios)
    stop_server

    write_summary_json
    write_summary_md
    echo
    cat "$OUT/summary.md"
}

main "$@"
