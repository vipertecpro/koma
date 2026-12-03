# Benchmark: profile+episode_talk+episode_talk_signed+comments+comments_signed+safety_settings, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), AC Power, load average 21.37 25.23 17.80 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 8c515c7 plus uncommitted changes, binary built 2026-12-03T15:45:43
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| profile | `GET /@demo` | 7080 | 4.92 | 7.86 | 83.12 | 85.2 |
| episode_talk | `GET /series/pok-mon-concierge/ep/4` | 7048 | 5.79 | 11.31 | 29.41 | 75.4 |
| comments | `GET /p/5988 (only discussion)` | 11579 | 4.14 | 5.4 | 6.52 | 70.5 |
| episode_talk_signed | `GET /series/pok-mon-concierge/ep/4 as demo@koma.test` | 5249 | 8.48 | 13.15 | 19.47 | 71.5 |
| comments_signed | `GET /p/5988 (only discussion) as demo@koma.test` | 5058 | 7.67 | 17.54 | 31.61 | 58 |
| safety_settings | `GET /settings/safety as demo@koma.test` | 6729 | 3.5 | 7.84 | 81.56 | 53.3 |

Idle RSS after startup: 22.3 MB.
