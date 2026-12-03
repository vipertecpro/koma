# Benchmark: watchlist+fan_card, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), AC Power, load average 64.00 73.80 56.16 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 3f3e01e plus uncommitted changes, binary built 2026-12-03T16:06:03
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| fan_card | `GET /@demo/card` | 8078 | 5.93 | 8.39 | 12.04 | 57.8 |
| watchlist | `GET /@demo/watchlist` | 14153 | 3.35 | 4.65 | 6.6 | 53.6 |

Idle RSS after startup: 22.4 MB.
