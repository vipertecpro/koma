# Benchmark: all, 2026-12-02

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), AC Power, load average 6.50 4.09 3.84 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit 7a06de7 plus uncommitted changes, binary built 2026-12-02T23:44:20
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| up | `GET /up` | 175927 | 0.26 | 0.52 | 0.76 | 31.7 |
| meta | `GET /api/v1/meta` | 137838 | 0.34 | 0.63 | 0.91 | 38 |
| landing | `GET /` | 33766 | 1.46 | 1.79 | 2 | 63.2 |
| design | `GET /design` | 67895 | 0.71 | 1.19 | 1.64 | 57.9 |
| profile | `GET /@demo` | 28186 | 1.71 | 2.25 | 2.62 | 61 |
| followers | `GET /@demo/followers` | 10755 | 4.56 | 5.61 | 6.36 | 69.8 |
| series | `GET /series` | 13789 | 3.54 | 4.3 | 4.71 | 70.5 |
| series_search | `GET /series?q=academy` | 10518 | 4.69 | 5.67 | 6.26 | 62.5 |
| series_genre | `GET /series?genre=Mecha` | 11921 | 4.09 | 5.3 | 6.16 | 62.6 |
| series_show | `GET /series/starfall-academy` | 17912 | 2.76 | 3.37 | 3.79 | 61.3 |
| episode | `GET /series/starfall-academy/ep/1` | 21945 | 2.25 | 2.74 | 3.1 | 61.3 |

Idle RSS after startup: 22.6 MB.
