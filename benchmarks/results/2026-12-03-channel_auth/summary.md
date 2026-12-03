# Benchmark: channel_auth, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), AC Power, load average 8.68 11.06 7.84 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 8c515c7 plus uncommitted changes, binary built 2026-12-03T15:36:54
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| channel_auth | `POST /broadcasting/auth?socket_id=1.1&channel_name=private-users.1 (signed in)` | 1468 | 27.36 | 62.56 | 89.21 | 67.2 |

Idle RSS after startup: 22.6 MB.
