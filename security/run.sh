#!/usr/bin/env bash
# Runs Koma's security checks and writes one report per tool, plus summary.md, to
# security/reports/<YYYY-MM-DD>/. Exits non-zero if any check that ran failed.
#
#   security/run.sh
#
# A check whose tool isn't installed, or that needs Docker while Docker is stopped, is
# skipped and says so. What each check looks for is in security/README.md.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/security/reports/$(date +%F)"
SUMMARY="$OUT/summary.md"
FAILED=0

# Images for the Docker-based scanners that milestone M8 turns on. Pin each to a digest
# (image@sha256:...) before relying on it: scanners are a favourite supply-chain target.
SEMGREP_IMAGE="semgrep/semgrep:latest"
OSV_SCANNER_IMAGE="ghcr.io/google/osv-scanner:latest"
TRIVY_IMAGE="aquasec/trivy:latest"

have() { command -v "$1" >/dev/null; }

verdict() { if [ "$1" -eq 0 ]; then echo PASS; else echo FAIL; fi; }

# record CHECK RESULT REPORT NOTE: prints one line and adds a row to summary.md.
record() {
    printf '%-12s %-8s %s\n' "$1" "$2" "$4"
    printf '| %s | %s | %s | %s |\n' "$1" "$2" "$3" "$4" >>"$SUMMARY"
    if [ "$2" = FAIL ]; then FAILED=$((FAILED + 1)); fi
}

not_installed() { record "$1" SKIPPED - "skipped: not installed ($2)"; }

# Secrets committed anywhere in the history, on every branch.
check_gitleaks() {
    have gitleaks || { not_installed gitleaks "brew install gitleaks"; return 0; }
    local code=0
    gitleaks git --config .gitleaks.toml --redact --no-banner --no-color \
        --report-format json --report-path "$OUT/gitleaks.json" . >"$OUT/gitleaks.txt" 2>&1 || code=$?
    record gitleaks "$(verdict "$code")" gitleaks.json \
        "$(jq length "$OUT/gitleaks.json" 2>/dev/null || echo '?') findings, $(grep -o '[0-9]* commits scanned' "$OUT/gitleaks.txt" || echo 'see gitleaks.txt')"
}

# Rust dependencies with a published security advisory (RustSec).
check_cargo_audit() {
    have cargo-audit || { not_installed cargo-audit "cargo install --locked cargo-audit"; return 0; }
    local code=0
    cargo audit --json >"$OUT/cargo-audit.json" 2>"$OUT/cargo-audit.txt" || code=$?
    record cargo-audit "$(verdict "$code")" cargo-audit.json \
        "$(jq -r '"\(.vulnerabilities.count) vulnerabilities, \([.warnings[][]] | length) warnings, \(.lockfile."dependency-count") crates"' \
            "$OUT/cargo-audit.json" 2>/dev/null || echo 'see cargo-audit.txt')"
}

# Advisories again, plus licences, banned or duplicated crates and crate sources (deny.toml).
check_cargo_deny() {
    have cargo-deny || { not_installed cargo-deny "cargo install --locked cargo-deny"; return 0; }
    local code=0
    # The inclusion graph (why each crate is in the tree) is long; `cargo deny check` shows it.
    cargo deny --color never check --hide-inclusion-graph >"$OUT/cargo-deny.txt" 2>&1 || code=$?
    record cargo-deny "$(verdict "$code")" cargo-deny.txt \
        "$(tail -1 "$OUT/cargo-deny.txt"); $(grep -c '^warning\[' "$OUT/cargo-deny.txt" || true) warnings"
}

# npm packages that ship to browsers (devDependencies only run on our machines).
check_npm_audit() {
    have npm || { not_installed npm-audit "install Node.js"; return 0; }
    local code=0
    npm audit --omit=dev --json >"$OUT/npm-audit.json" 2>"$OUT/npm-audit.txt" || code=$?
    record npm-audit "$(verdict "$code")" npm-audit.json \
        "$(jq -r '.metadata.vulnerabilities | "\(.total) vulnerabilities (\(.critical) critical, \(.high) high, \(.moderate) moderate, \(.low) low)"' \
            "$OUT/npm-audit.json" 2>/dev/null || echo 'see npm-audit.txt')"
}

# Rust lints, with every warning treated as an error.
check_clippy() {
    local code=0 note="no warnings"
    cargo clippy --all-targets --color never -- -D warnings >"$OUT/clippy.txt" 2>&1 || code=$?
    if [ "$code" -ne 0 ]; then
        note="$(grep -m1 -E 'could not compile|^error' "$OUT/clippy.txt" || echo 'see clippy.txt')"
    fi
    record clippy "$(verdict "$code")" clippy.txt "$note"
}

# The source tree goes in read-only; each report comes back on stdout.
docker_scan() { docker run --rm -v "$ROOT:/src:ro" -w /src "$@"; }

sarif_results() { jq '[.runs[].results[]] | length' "$OUT/$1" 2>/dev/null || echo '?'; }

# Static analysis: patterns of insecure code in Rust, TypeScript, shell and config.
check_semgrep() {
    local code=0
    docker_scan "$SEMGREP_IMAGE" semgrep scan --config p/default --metrics off --error --sarif --quiet \
        >"$OUT/semgrep.sarif" 2>"$OUT/semgrep.txt" || code=$?
    record semgrep "$(verdict "$code")" semgrep.sarif "$(sarif_results semgrep.sarif) findings"
}

# Known vulnerabilities in every lockfile, from the OSV database.
check_osv_scanner() {
    local code=0
    docker_scan "$OSV_SCANNER_IMAGE" scan source --recursive /src --format json \
        >"$OUT/osv-scanner.json" 2>"$OUT/osv-scanner.txt" || code=$?
    record osv-scanner "$(verdict "$code")" osv-scanner.json "see report"
}

# Vulnerable packages and risky configuration. Secret scanning is gitleaks' job, and
# leaving it off here keeps .env's real values out of this report.
check_trivy() {
    local code=0
    docker_scan "$TRIVY_IMAGE" fs --scanners vuln,misconfig --skip-dirs node_modules,target \
        --exit-code 1 --format sarif /src >"$OUT/trivy.sarif" 2>"$OUT/trivy.txt" || code=$?
    record trivy "$(verdict "$code")" trivy.sarif "$(sarif_results trivy.sarif) findings"
}

check_docker_scanners() {
    local tool
    if ! have docker || ! docker info >/dev/null 2>&1; then
        for tool in semgrep osv-scanner trivy zap nuclei sqlmap; do
            record "$tool" SKIPPED - "skipped: Docker not running"
        done
        return 0
    fi
    check_semgrep
    check_osv_scanner
    check_trivy
    # Dynamic scans attack a running app, so they only ever target the local server.
    for tool in zap nuclei sqlmap; do
        record "$tool" SKIPPED - "skipped: dynamic scans arrive in M8, against the local app only"
    done
}

start_summary() {
    local changes=""
    [ -z "$(git status --porcelain 2>/dev/null)" ] || changes=" plus uncommitted changes"
    {
        echo "# Security checks, $(date +%F)"
        echo
        echo "Commit $(git rev-parse --short HEAD 2>/dev/null || echo none)$changes, checked by security/run.sh."
        echo
        echo "| Check | Result | Report | Notes |"
        echo "|---|---|---|---|"
    } >"$SUMMARY"
}

version_of() {
    if have "$1"; then echo "- $1: $("${@:2}" 2>/dev/null | head -1)"; fi
    return 0
}

finish_summary() {
    {
        echo
        if [ "$FAILED" -gt 0 ]; then
            echo "**$FAILED check(s) failed.** The report next to each FAIL has the details."
        else
            echo "Every check that ran passed."
        fi
        echo
        echo "Tools:"
        version_of gitleaks gitleaks version
        version_of cargo-audit cargo-audit --version
        version_of cargo-deny cargo deny --version
        version_of npm npm --version
        version_of cargo-clippy cargo clippy --version
    } >>"$SUMMARY"
}

main() {
    cd "$ROOT"
    # A second run on the same day replaces that day's reports, so none can go stale.
    rm -rf "$OUT"
    mkdir -p "$OUT"
    start_summary
    echo "Reports: ${OUT#"$ROOT"/}/"
    echo
    check_gitleaks
    check_cargo_audit
    check_cargo_deny
    check_npm_audit
    check_clippy
    check_docker_scanners
    finish_summary
    find "$OUT" -type f -empty -delete
    echo
    echo "Summary: ${SUMMARY#"$ROOT"/}"
    if [ "$FAILED" -gt 0 ]; then exit 1; fi
}

main "$@"
