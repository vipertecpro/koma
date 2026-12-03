# Benchmark: saved+tag, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 15.13 33.86 30.92 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 19b8256 plus uncommitted changes, binary built 2026-12-03T19:12:31
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| saved | `GET /saved` | 231 | 164.45 | 513.01 | 713.03 | 68.4 |
| tag | `GET /tags/rewatch` | 163 | 253.66 | 774.53 | 913.14 | 60 |

Idle RSS after startup: 22.4 MB.
