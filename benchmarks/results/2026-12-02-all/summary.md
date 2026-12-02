# Benchmark: all, 2026-12-02

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 35.26 11.82 6.53 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit 7e7df6a, binary built 2026-12-02T22:27:32
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| up | `GET /up` | 178950 | 0.24 | 0.53 | 0.97 | 23 |
| meta | `GET /api/v1/meta` | 153712 | 0.31 | 0.51 | 0.77 | 28.9 |
| landing | `GET /` | 36576 | 1.31 | 1.73 | 2.16 | 53 |
| design | `GET /design` | 74790 | 0.64 | 1.09 | 1.45 | 48.8 |

Idle RSS after startup: 21.1 MB.
