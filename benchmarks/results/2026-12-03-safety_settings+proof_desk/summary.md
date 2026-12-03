# Benchmark: safety_settings+proof_desk, 2026-12-03

- Machine: Apple M5, 10 cores (4 performance + 6 efficiency), 16 GB, macOS 27.3 (26C5047e), Battery Power, load average 53.96 62.34 37.51 at start
- Build: rustc 1.100.1 (20ddd0171 2026-11-25), laravel-rust 0.1.5, commit 9ca4149 plus uncommitted changes, binary built 2026-12-03T19:08:24
- Server: release binary, APP_ENV=production, SESSION_DRIVER=cookie, frontend assets built
- Load: oha 1.16.0, `-z 10s -c 50`, 3s warm-up, median of 3 runs

| Scenario | Request | req/s | p50 ms | p95 ms | p99 ms | Peak RSS MB |
|---|---|--:|--:|--:|--:|--:|
| safety_settings | `GET /settings/safety as demo@koma.test` | 10670 | 4.52 | 7.4 | 11.18 | 53.6 |
| proof_desk | `GET /desk/proofs as moderator@koma.test` | skipped: answered 302, expected 200 | | | | |

Idle RSS after startup: 13.7 MB.
