# Benchmark: channel_auth+messages_inbox+conversation+messages_pulse, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 41.18 40.39 34.10 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit d096964 plus uncommitted changes, binary built 2026-12-03T19:14:34
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| channel_auth | `POST /broadcasting/auth?socket_id=1.1&channel_name=private-users.1 (signed in)` | 22509 | 2.13 | 2.78 | 3.36 | 60.8 |
| messages_inbox | `GET /messages (signed in)` | 8988 | 5.31 | 7.11 | 9.22 | 50.3 |
| conversation | `GET /messages/1 (signed in)` | 6039 | 7.89 | 10.75 | 13.95 | 54.2 |
| messages_pulse | `GET /messages/pulse (signed in)` | 15885 | 2.96 | 4.32 | 5.92 | 54.3 |

Idle RSS after startup: 22.9 MB.
