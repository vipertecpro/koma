# Benchmark: channel_auth+messages_inbox+conversation+messages_pulse, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 14.93 7.92 8.28 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit d0a430b plus uncommitted changes, binary built 2026-12-03T19:51:41
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| channel_auth | `POST /broadcasting/auth?socket_id=1.1&channel_name=private-users.1 (signed in)` | 21694 | 2.2 | 2.88 | 3.65 | 61.9 |
| messages_inbox | `GET /messages (signed in)` | 8504 | 5.66 | 7.29 | 9.37 | 66.9 |
| conversation | `GET /messages/1 (signed in)` | 5340 | 8.92 | 13.36 | 17.81 | 69.3 |
| messages_pulse | `GET /messages/pulse (signed in)` | 14706 | 3.14 | 4.99 | 7.84 | 54.8 |

Idle RSS after startup: 22.9 MB.
