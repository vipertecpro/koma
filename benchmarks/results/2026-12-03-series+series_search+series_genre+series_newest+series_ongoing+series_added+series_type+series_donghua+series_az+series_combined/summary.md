# Benchmark: series+series_search+series_genre+series_newest+series_ongoing+series_added+series_type+series_donghua+series_az+series_combined, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 4.18 3.00 2.57 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.4, commit a369375 plus uncommitted changes, binary built 2026-12-03T14:07:22
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets vite-dev-server
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| series | `GET /series` | 12134 | 4.07 | 4.89 | 5.58 | 77.5 |
| series_search | `GET /series?q=academy` | 19082 | 2.6 | 3.1 | 3.4 | 77.7 |
| series_genre | `GET /series?genre=Mecha` | 9193 | 5.34 | 6.45 | 7.39 | 73.6 |
| series_newest | `GET /series?sort=newest` | 11551 | 4.26 | 5.14 | 5.96 | 67.3 |
| series_ongoing | `GET /series?status=airing` | 12614 | 3.91 | 4.68 | 5.22 | 69.4 |
| series_added | `GET /series?sort=added` | 12826 | 3.86 | 4.58 | 5 | 69.5 |
| series_type | `GET /series?format=movie` | 11542 | 4.21 | 5.48 | 6.66 | 69.7 |
| series_donghua | `GET /series?origin=cn` | 13037 | 3.68 | 4.93 | 6.22 | 69.9 |
| series_az | `GET /series?letter=m` | 7488 | 6.52 | 7.99 | 9.51 | 69.7 |
| series_combined | `GET /series?genre=Action&format=tv&sort=newest` | 10562 | 4.52 | 5.64 | 7.04 | 69.8 |

Idle RSS after startup: 22.9 MB.
