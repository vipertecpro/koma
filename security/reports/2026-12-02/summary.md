# Security checks, 2026-12-02

Commit a4cc864, checked by security/run.sh.

| Check | Result | Report | Notes |
|---|---|---|---|
| gitleaks | PASS | gitleaks.json | 0 findings, 7 commits scanned |
| cargo-audit | PASS | cargo-audit.json | 0 vulnerabilities, 0 warnings, 448 crates |
| cargo-deny | PASS | cargo-deny.txt | advisories ok, bans ok, licenses ok, sources ok; 16 warnings |
| npm-audit | PASS | npm-audit.json | 0 vulnerabilities (0 critical, 0 high, 0 moderate, 0 low) |
| clippy | PASS | clippy.txt | no warnings |
| semgrep | SKIPPED | - | skipped: Docker not running |
| osv-scanner | SKIPPED | - | skipped: Docker not running |
| trivy | SKIPPED | - | skipped: Docker not running |
| zap | SKIPPED | - | skipped: Docker not running |
| nuclei | SKIPPED | - | skipped: Docker not running |
| sqlmap | SKIPPED | - | skipped: Docker not running |

Every check that ran passed.

Tools:
- gitleaks: 8.30.1
- cargo-audit: cargo-audit 0.23.0
- cargo-deny: cargo-deny 0.22.2
- npm: 11.20.0
- cargo-clippy: clippy 0.1.100 (20ddd01716 2026-11-25)
