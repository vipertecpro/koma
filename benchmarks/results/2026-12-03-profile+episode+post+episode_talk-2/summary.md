# Benchmark: profile+episode+post+episode_talk, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 6.24 12.62 12.68 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit a330cf6 plus uncommitted changes, binary built 2026-12-03T03:47:18
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| profile | `GET /@demo` | 8161 | 6.04 | 7.1 | 7.85 | 67.2 |
| episode | `GET /series/spirited-away/ep/1` | 16953 | 2.92 | 3.49 | 3.86 | 68.4 |
| post | `GET /p/6045` | 21206 | 2.34 | 2.78 | 3.12 | 68.8 |
| episode_talk | `GET /series/the-animatrix/ep/8` | 9741 | 5.07 | 6.03 | 6.67 | 71.3 |

Idle RSS after startup: 22.9 MB.
