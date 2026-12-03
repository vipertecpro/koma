# Benchmark: post+post_busy+comments, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 5.65 3.47 3.88 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit f148c07 plus uncommitted changes, binary built 2026-12-03T12:05:03
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| post | `GET /p/6045` | 20086 | 2.46 | 3.05 | 3.55 | 63.2 |
| post_busy | `GET /p/5988` | 20001 | 2.44 | 3.01 | 3.48 | 61.8 |
| comments | `GET /p/5988 (only discussion)` | 9482 | 5.16 | 6.3 | 7.5 | 63.7 |

Idle RSS after startup: 22.5 MB.
