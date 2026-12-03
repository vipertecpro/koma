# Benchmark: notifications+unread+saved+tag+home_busy, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 6.24 6.82 16.04 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit cf955b1 plus uncommitted changes, binary built 2026-12-03T19:28:46
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| home_busy | `GET /home` | 905 | 2.91 | 242.07 | 1117.69 | 60.1 |
| saved | `GET /saved` | 7304 | 6.31 | 9.8 | 14.99 | 65.5 |
| tag | `GET /tags/rewatch` | 7595 | 6.28 | 8.74 | 11.77 | 68.2 |
| notifications | `GET /notifications` | 3192 | 0.79 | 80.13 | 369.7 | 69.2 |
| unread | `GET /notifications/unread` | 2275 | 0.44 | 108.27 | 479.66 | 62.3 |

Idle RSS after startup: 22.5 MB.
