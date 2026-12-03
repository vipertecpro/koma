# Benchmarks

How fast is Koma, how much memory does it use, and did the last change make it worse?
This folder answers those questions the same way every time, so numbers from different
days can be compared.

| File | What it does |
|---|---|
| `run.sh` | The main harness: builds the release binary, serves it, runs [oha](https://github.com/hatoo/oha) against each scenario, writes results |
| `scenarios.txt` | The requests to measure, one per line |
| `budgets.json` | The performance budget for each scenario |
| `check-budgets.sh` | Compares the latest results with the budgets; exits non-zero on a breach |
| `serve.sh` | Serves the release build on the benchmark port, for the tools below |
| `ab.sh` | The classic ApacheBench run, for comparing with numbers you know from PHP |
| `k6/journey.js` | A [k6](https://k6.io) script: visitors moving through several pages |
| `hyperfine.sh` | Times developer loops: an incremental release build, seeding the database |
| `lib.sh` | Helpers shared by the scripts (start, wait for, measure and stop the server) |
| `results/` | One folder per run, kept in the repository |

## Quick start

```bash
benchmarks/run.sh --only up          # one scenario, about a minute plus the build
benchmarks/run.sh                    # every scenario
benchmarks/check-budgets.sh          # did the latest run stay within budget?
```

## The method, and why

A benchmark is an experiment. These rules keep it a fair one.

1. **Release build.** `cargo build --release` turns on the optimiser. A debug build is
   often several times slower, and nobody deploys one, so its numbers mean nothing.
2. **A dedicated server, not the dev server.** `run.sh` starts `target/release/koma` on
   port 8090 (`--port` to change it), away from Herd and `npm run dev`, with
   `APP_ENV=production` and `APP_DEBUG=false` like a real deploy. That also turns off
   per-request logging, which would otherwise be part of what we measure.
3. **A chosen session driver.** With `SESSION_DRIVER=database`, every anonymous page
   view writes a row to the `sessions` table, because a load tester never sends the
   cookie back. That's a real cost worth measuring, but it's a different experiment
   from measuring the app alone. `run.sh` uses `cookie` unless you pass
   `--session-driver database`, and records which one ran.
4. **Warm-up.** The first requests open database connections and fill caches. Three
   seconds of unrecorded load per scenario gets that out of the way.
5. **Three runs, median reported.** One run can be unlucky: a backup starts, the laptop
   throttles. The median of three ignores one outlier in either direction. Each number
   (req/s, p50, p95, p99) is the median of its own three values.
6. **Raw output kept.** oha's full JSON report for every run is saved in `raw/`, so
   anyone can recompute or question a number later.
7. **The machine noted.** Chip, cores, memory, macOS version, power source, load average,
   Rust version, laravel-rust version, git commit and whether there were uncommitted
   changes are saved with every result. Numbers from different machines aren't
   comparable; numbers from a laptop on battery with a build running next to it barely
   are. `run.sh` warns about the battery.

The server's memory is measured too: resident set size (RSS, the memory actually held
in RAM) once it's idle after startup, and the peak while each scenario runs, sampled
with `ps` every 200 ms.

## Running it

```bash
benchmarks/run.sh [options]

  --only up,meta              scenarios to run (default: all of scenarios.txt)
  --session-driver database   cookie (default), database, redis, file or memory
  --duration 10s              length of each measured run
  --connections 50            concurrent connections
  --runs 3                    measured runs per scenario
  --warmup 3s                 warm-up per scenario
  --port 8090                 benchmark server port
  --no-build                  reuse target/release/koma instead of building
```

Each run writes `benchmarks/results/<YYYY-MM-DD>-<scenarios>/`:

- `summary.md`: the table to read or paste into a pull request
- `summary.json`: the same numbers for scripts, with every run, machine and settings
- `env.txt`: the settings the server ran with (never secrets like `APP_KEY`)
- `server.log`: anything the server printed, kept out of git (a busy run's log can pass 100 MB)
- `raw/<scenario>-run<N>.json`: oha's full report for each run

A second run on the same day gets `-2`, `-3` and so on; nothing is overwritten.

HTML pages render the Vite asset tags too. `env.txt` records `ASSETS=built` after
`npm run build`, or `vite-dev-server` while `npm run dev` is running. Run `npm run build`
first when you measure pages for real.

### Adding a scenario

Add a line to `scenarios.txt` (name, method, path, expected status) and a budget to
`budgets.json`. A scenario whose route doesn't answer with the expected status is
skipped and reported rather than measured: load-testing a 404 page tells you nothing.

The app's API isn't load-tested here. Every request it answers needs a fan's token, and each
fan may make 300 a minute, so a single client hammering it measures the rate limiter: after
the first 300, every answer is a 429. Its reads go through the same code as the web pages
(`posts::hydrate`, for example), which these scenarios do measure.

Paths can use placeholders looked up in the database when the run starts, so the same file
works with any seed: `{series}` (the most-watched series), `{character}` (its lead),
`{post}` (the newest open post), and `{busy_series}`/`{busy_episode}` (the episode with the
most posts).

## Reading oha's output

[oha](https://github.com/hatoo/oha) keeps a fixed number of connections (`-c 50`) busy
for a fixed time (`-z 10s`): each connection sends a request, waits for the response,
and sends the next. In the JSON report:

- `summary.requestsPerSec`: throughput, responses per second. Higher is better.
- `latencyPercentiles`: in seconds (we convert to milliseconds). **p50** is the median
  request; **p95** means 95% of requests were at least this fast, so 1 in 20 was
  slower; **p99** is 1 in 100. Users feel the slow tail, which is why budgets use p95
  rather than the average.
- `statusCodeDistribution`: how many responses had each status. A fast stream of 500s
  is not a fast app, so `run.sh` counts any status other than the expected one.
- `errorDistribution`: requests that got no response at all (refused, reset, timed out).

Because each connection waits for its response before sending the next request, an
overloaded server slows the test down too, and latency under overload looks better than
users would see it. For a fixed request rate instead, oha has `-q <per second>` with
`--latency-correction`.

Remember that oha and the server share the same ten cores here, so they compete for CPU.
On a real deployment, the client would be another machine.

## Reading ab's output

`ab.sh` runs [ApacheBench](https://httpd.apache.org/docs/2.4/programs/ab.html), the tool
many PHP developers already know:

```bash
benchmarks/serve.sh    # terminal 1
benchmarks/ab.sh       # terminal 2: ab -k -n 20000 -c 50 against /up and /
```

- `Requests per second`: throughput, the number most people quote.
- `Time per request` appears twice: the first is the latency one client sees; the
  second ("across all concurrent requests") is just 1 / requests per second.
- `Failed requests`: ab counts a response as failed when its **length** differs from the
  first one, so pages with a changing token can show "failures" that aren't errors.
  Check `Non-2xx responses` for real ones.
- `Percentage of the requests served within a certain time`: the percentiles, in whole
  milliseconds, so fast endpoints show 0 or 1.

ab is a single thread speaking HTTP/1.0, so on a fast server it measures ab nearly as
much as the app. Use it to compare with numbers you have from PHP, and `run.sh` for the
numbers we track.

## Reading k6's output

`k6/journey.js` simulates visitors rather than a single URL. Each virtual user (VU)
loads the landing page, makes an Inertia visit to the design page (the JSON request a
browser sends when you click a link), fetches the meta API, and pauses a second between
steps. VUs keep their cookies, like browsers.

```bash
benchmarks/serve.sh                                   # terminal 1
k6 run benchmarks/k6/journey.js                       # terminal 2
k6 run -e VUS=200 -e HOLD=2m benchmarks/k6/journey.js
k6 run --summary-export "benchmarks/results/$(date +%F)-k6.json" benchmarks/k6/journey.js
```

- **Thresholds** come first: each line is a pass/fail rule from the script, such as
  `http_req_duration{step:landing}` p(95) under 60 ms. If one fails, k6 exits non-zero.
- **checks**: assertions about each response (status 200, an Inertia page, JSON).
- **http_req_duration**: latency, overall and per step (`{ step:landing }` and so on).
- **http_req_failed**: the share of requests that failed.
- **iterations**: how many complete journeys ran.

Because of the pauses, k6's req/s is far below oha's. That's intended: it measures
whether the latency real visitors see stays low, not the server's top speed.

## Timing developer loops with hyperfine

```bash
benchmarks/hyperfine.sh     # RUNS=10 for more runs
```

[hyperfine](https://github.com/sharkdp/hyperfine) runs a command several times and
reports the mean, standard deviation and range. `hyperfine.sh` times an incremental
`cargo build --release` after touching `src/lib.rs` (what you wait for after editing a
handler) and `scripts/db.sh koma:seed --profile dev`, skipping the seed step when that
command doesn't exist. Seeding replaces the data in your dev database on every run.

## Performance budgets

A performance budget is a limit you agree on before measuring: "`/up` answers 95% of
requests within 25 ms and handles at least 5,000 requests per second". Without one,
every slowdown is small enough to accept on its own, and they add up.

`budgets.json` holds a p95 limit (`p95_ms`) and a throughput floor (`min_rps`) per
scenario. `check-budgets.sh` reads the latest results (or the folder you pass), prints
a table and exits non-zero when:

- a median p95 is over its budget,
- a median req/s is under its minimum,
- any response had the wrong status or failed, or
- nothing budgeted was measured at all.

Scenarios that weren't measured show as SKIP. The current budgets are deliberately
generous because they were set before any baseline existed. Once a few runs on a quiet
machine agree, tighten them, for example to twice the measured p95 and half the
measured req/s, so they catch real regressions without failing on noise.
