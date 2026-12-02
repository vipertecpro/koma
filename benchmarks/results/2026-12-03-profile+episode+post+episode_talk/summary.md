# Benchmark: profile+episode+post+episode_talk, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 6.28 7.99 5.49 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit a330cf6 plus uncommitted changes, binary built 2026-12-03T03:17:35
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| profile | `GET /@demo` | 9011 | 5.49 | 6.6 | 7.15 | 62.1 |
| episode | `GET /series/spirited-away/ep/1` | 17105 | 2.9 | 3.54 | 4.02 | 63.7 |
| post | `GET /p/6045` | 21168 | 2.34 | 2.79 | 3.11 | 59.6 |
| episode_talk | `GET /series/the-animatrix/ep/8` | 7306 | 6.59 | 8.67 | 11.2 | 68.1 |

Idle RSS after startup: 23 MB.
