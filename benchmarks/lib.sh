# Shared helpers for the benchmark scripts. Source it, don't run it:
#
#   ROOT=/path/to/koma; source "$ROOT/benchmarks/lib.sh"
#
# It knows how to build the release binary, start it on the benchmark port with a
# chosen session driver, wait until it's healthy, sample its memory and stop it.

BIN="$ROOT/target/release/koma"
PORT="${BENCH_PORT:-8090}"
SESSION_DRIVER="${BENCH_SESSION_DRIVER:-cookie}"
SERVER_PID=""

die() {
    echo "error: $*" >&2
    exit 1
}

require() {
    local tool
    for tool in "$@"; do
        command -v "$tool" >/dev/null || die "$tool is not installed"
    done
}

base_url() { echo "http://127.0.0.1:$PORT"; }

build_release() {
    echo "==> cargo build --release"
    (cd "$ROOT" && cargo build --release)
    [ -x "$BIN" ] || die "cargo finished but there's no binary at $BIN"
}

# The settings the benchmark server runs with. Everything else comes from .env.
# APP_ENV=production turns off per-request logging and debug pages, like a real deploy.
# It also turns on TrustHosts, which answers 400 to any Host that isn't APP_URL's, so
# APP_URL must point at the benchmark server itself.
server_env() {
    echo "APP_ENV=production"
    echo "APP_DEBUG=false"
    echo "APP_URL=$(base_url)"
    echo "SERVER_HOST=127.0.0.1"
    echo "SERVER_PORT=$PORT"
    echo "SESSION_DRIVER=$SESSION_DRIVER"
    echo "LOG_LEVEL=warn"
    # Signed-in reads such as /home allow one fan 120 a minute; a load test is one fan.
    echo "KOMA_READS_PER_MINUTE=100000000"
}

# What the server effectively ran with: our overrides, then the settings it read from
# .env that change how much work a request does. Secrets never leave .env.
effective_env() {
    local key
    server_env
    for key in DB_CONNECTION CACHE_STORE QUEUE_CONNECTION SESSION_ENCRYPT INERTIA_SSR; do
        echo "$key=$(dotenv_value "$key")"
    done
    echo "ASSETS=$(asset_mode)"
}

dotenv_value() {
    grep -E "^$1=" "$ROOT/.env" 2>/dev/null | tail -1 | cut -d= -f2- || true
}

# Inertia pages link the Vite build when it exists, or the Vite dev server while
# public/hot exists. Either way the HTML we measure differs, so we record which.
asset_mode() {
    if [ -f "$ROOT/public/hot" ]; then
        echo "vite-dev-server"
    elif [ -f "$ROOT/public/build/manifest.json" ] || [ -f "$ROOT/public/build/.vite/manifest.json" ]; then
        echo "built"
    else
        echo "missing"
    fi
}

port_in_use() { lsof -nP -iTCP:"$1" -sTCP:LISTEN >/dev/null 2>&1; }

# start_server LOG_FILE: runs the binary in the background from the project root,
# because that's where it reads .env from.
start_server() {
    port_in_use "$PORT" && die "port $PORT is already in use; pick another with --port"
    # Word splitting is intended here: server_env prints one KEY=value per word.
    # shellcheck disable=SC2046
    (cd "$ROOT" && exec env $(server_env) "$BIN") >"$1" 2>&1 &
    SERVER_PID=$!
}

stop_server() {
    [ -n "$SERVER_PID" ] || return 0
    kill -TERM "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
    SERVER_PID=""
}

# http_status PATH [METHOD [CURL OPTIONS...]]: prints the status code, or 000 when nothing answered.
http_status() {
    local path="$1" method="${2:-GET}"
    shift $(($# < 2 ? $# : 2))
    curl -s -o /dev/null -w '%{http_code}' -X "$method" "$@" "$(base_url)$path" || true
}

# inertia_headers PATH PARTIAL prints, one per line, the headers of the request a page makes
# for a deferred prop: an Inertia partial reload of PARTIAL, written "Component:prop,prop".
# The asset version comes from the page itself; a stale one would get a 409 and a full reload.
inertia_headers() {
    local version path="$1" partial="$2"
    shift 2
    version="$(curl -s "$@" "$(base_url)$path" |
        perl -0ne 'print $1 if m{<script data-page="app" type="application/json">(.*?)</script>}s' |
        jq -r .version)"
    printf '%s\n' -H "X-Inertia: true" -H "X-Inertia-Version: $version" \
        -H "X-Inertia-Partial-Component: ${partial%%:*}" -H "X-Inertia-Partial-Data: ${partial#*:}"
}

# sign_in EMAIL prints a Cookie header for a session signed in as EMAIL with the seeded password,
# the way a browser gets one: GET /login for the CSRF cookie, then POST the form with it. With
# SESSION_DRIVER=cookie the session lives in the cookie, so it stays valid for the whole run.
sign_in() {
    local jar token status
    jar="$(mktemp)"
    curl -s -o /dev/null -c "$jar" -b "$jar" "$(base_url)/login"
    token="$(awk '$6 == "XSRF-TOKEN" { print $7 }' "$jar" | perl -pe 's/%([0-9A-Fa-f]{2})/chr(hex($1))/ge')"
    status="$(curl -s -o /dev/null -w '%{http_code}' -c "$jar" -b "$jar" -X POST \
        -H "X-XSRF-TOKEN: $token" --data-urlencode "email=$1" --data-urlencode "password=password" \
        "$(base_url)/login")"
    [ "$status" = 302 ] || [ "$status" = 303 ] || { rm -f "$jar"; die "signing in as $1 answered $status"; }
    # curl writes HttpOnly cookies (the session) as "#HttpOnly_host ...", not as comments.
    awk '{ sub(/^#HttpOnly_/, "") } !/^#/ && NF >= 7 { printf "%s%s=%s", sep, $6, $7; sep = "; " }' "$jar"
    rm -f "$jar"
}

wait_for_up() {
    local tries=0
    until [ "$(http_status /up)" = 200 ]; do
        kill -0 "$SERVER_PID" 2>/dev/null || die "the server exited while starting; see $1"
        tries=$((tries + 1))
        [ "$tries" -lt 150 ] || die "/up didn't answer 200 within 30 seconds; see $1"
        sleep 0.2
    done
}

# Resident set size in KB: the memory the process actually holds in RAM.
rss_kb() { ps -o rss= -p "$1" | tr -d ' '; }

# Samples the server's RSS every 200 ms into FILE until stop_rss_sampler. The highest
# sample is the peak; a spike shorter than 200 ms can slip between two samples.
start_rss_sampler() {
    RSS_FILE="$1"
    RSS_STOP="$1.stop"
    rm -f "$RSS_STOP"
    (while [ ! -f "$RSS_STOP" ] && kill -0 "$SERVER_PID" 2>/dev/null; do
        rss_kb "$SERVER_PID" >>"$RSS_FILE" || true
        sleep 0.2
    done) &
    RSS_SAMPLER_PID=$!
}

stop_rss_sampler() {
    touch "$RSS_STOP"
    wait "$RSS_SAMPLER_PID" 2>/dev/null || true
    rm -f "$RSS_STOP"
}

peak_rss_kb() { sort -n "$RSS_FILE" | tail -1; }
