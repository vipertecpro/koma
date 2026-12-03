> **Experiment, not a baseline.** Run with `CACHE_STORE=memory` in the shell to test whether the long tails of the throttled routes in `2026-12-03-notifications+unread+saved+tag+home_busy` come from the rate limiter's counter row in the database cache store. They do: with the counter in memory, `/notifications` goes from p95 80 ms to 12 ms and `/home` from 242 ms to 19 ms. See docs/14 section 10.

# Benchmark: notifications+unread+home_busy, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 9.12 9.28 15.23 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit cf955b1 plus uncommitted changes, binary built 2026-12-03T19:28:46
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 5s -c 50`, 2s warm-up, median of 1 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| home_busy | `GET /home` | 3227 | 14.96 | 18.6 | 22.46 | 98.7 |
| notifications | `GET /notifications` | 7122 | 4.91 | 11.56 | 45.67 | 98.9 |
| unread | `GET /notifications/unread` | 5493 | 3.14 | 7.04 | 206.28 | 68.4 |

Idle RSS after startup: 22.5 MB.
