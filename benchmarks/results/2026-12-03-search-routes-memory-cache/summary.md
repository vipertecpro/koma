# Benchmark: search+search_kind+quick+quick_typo+preview, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 3.11 3.94 3.19 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 42a69e7 plus uncommitted changes, binary built 2026-12-03T19:55:25
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| search | `GET /search?q=spirited` | 2589 | 18.4 | 25.6 | 34.79 | 58 |
| search_kind | `GET /search?q=spirited&kind=series` | 2473 | 17.46 | 29.23 | 94.9 | 60.7 |
| quick | `GET /search/quick?q=spirited` | 2173 | 21.38 | 34.48 | 45.85 | 53.1 |
| quick_typo | `GET /search/quick?q=sirited` | 5941 | 8.03 | 11.21 | 15.47 | 53.7 |
| preview | `GET /previews/series/spirited-away` | 15023 | 3.19 | 4.16 | 4.72 | 50.5 |

Idle RSS after startup: 22.5 MB.
