# Benchmark: search+search_kind+quick+quick_typo+explore+preview, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 13.93 11.57 9.85 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 42a69e7 plus uncommitted changes, binary built 2026-12-03T19:55:25
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| search | `GET /search?q=spirited` | 1689 | 4 | 173.96 | 543.82 | 51.8 |
| search_kind | `GET /search?q=spirited&kind=series` | 1598 | 3.51 | 193.16 | 550.26 | 55.5 |
| quick | `GET /search/quick?q=spirited` | 1703 | 4.3 | 171.02 | 558.3 | 53.5 |
| quick_typo | `GET /search/quick?q=sirited` | 2658 | 1.77 | 99.69 | 427.58 | 50 |
| explore | `GET /explore` | 17446 | 2.77 | 3.82 | 4.76 | 51.9 |
| preview | `GET /previews/series/spirited-away` | 2329 | 0.92 | 122.78 | 461.22 | 51.8 |

Idle RSS after startup: 22.3 MB.
