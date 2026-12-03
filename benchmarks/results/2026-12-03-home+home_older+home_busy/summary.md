# Benchmark: home+home_older+home_busy, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), AC Power, load average 14.95 24.44 21.84 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 8c515c7 plus uncommitted changes, binary built 2026-12-03T15:54:02
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| home | `GET /home` | 2127 | 1.9 | 149.08 | 422.59 | 67.7 |
| home_older | `GET /home?before=466 (only feed)` | 3748 | 0.77 | 58.9 | 334.15 | 60.7 |
| home_busy | `GET /home` | 2371 | 1.81 | 133.22 | 407.91 | 53.3 |

Idle RSS after startup: 22.1 MB.
