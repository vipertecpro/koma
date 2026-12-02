# Security checks

No single tool finds every kind of security problem, so Koma runs several, each looking
at a different layer: the code we write, the code we depend on, the secrets we might
leak, and the running app. One command runs everything available:

```bash
security/run.sh
```

It writes one report per tool to `security/reports/<YYYY-MM-DD>/`, plus a `summary.md`
with PASS, FAIL or SKIPPED for each, and exits non-zero if any check that ran failed. A
second run on the same day replaces that day's reports.

## What runs now

| Check | Looks for | Config | Report |
|---|---|---|---|
| [gitleaks](https://github.com/gitleaks/gitleaks) | Secrets (API keys, private keys, passwords) in any commit, on any branch | `.gitleaks.toml` | `gitleaks.json` |
| [cargo audit](https://rustsec.org) | Rust dependencies with a published security advisory | | `cargo-audit.json` |
| [cargo deny](https://embarkstudios.github.io/cargo-deny/) | Advisories again, plus licences, duplicate or banned crates, and where crates come from | `deny.toml` | `cargo-deny.txt` |
| [npm audit](https://docs.npmjs.com/cli/commands/npm-audit) | npm packages with known vulnerabilities, production dependencies only | | `npm-audit.json` |
| [clippy](https://doc.rust-lang.org/clippy/) | Rust lints, with every warning treated as an error | | `clippy.txt` |

Install the Rust tools once with `cargo install --locked cargo-audit cargo-deny`, and
gitleaks with `brew install gitleaks`. A missing tool is reported as SKIPPED, not
silently ignored.

### Secrets: gitleaks

gitleaks reads every commit in the history, because deleting a secret in a later
commit doesn't remove it from the earlier one: anyone with the repository can still read
it. If gitleaks finds a real secret, rotate it first (change the password or revoke the
key), then think about rewriting history.

`.gitleaks.toml` starts from gitleaks' built-in rules and adds one for passwords inside
connection URLs (`postgres://user:<password>@host`), the secret this app is most likely
to leak. It allows exactly two known non-secrets: the `change-me` placeholders in
`.env.example`, and the throwaway Postgres password in the CI workflow. Reports are
written with `--redact`, so they never contain the secret itself.

To check before each commit rather than after, run
`gitleaks git --staged --pre-commit` in a git pre-commit hook.

### Dependencies: cargo audit, cargo deny, npm audit

Most of the code in Koma's binary is other people's. `cargo audit` and `npm audit`
compare our lockfiles (`Cargo.lock`, `package-lock.json`) with databases of known
vulnerabilities. `npm audit --omit=dev` leaves out devDependencies, which run on our
machines and in CI but never ship to users.

`cargo deny` checks policy as well as advisories (`deny.toml`):

- **licences**: every crate must use a licence from our allow-list (MIT, Apache-2.0,
  BSD, ISC and similar permissive licences). A crate with an unknown licence, or none,
  fails until someone reviews it. `cargo deny list` shows who uses what.
- **bans**: two versions of the same crate are reported as warnings (they compile twice
  and grow the binary); `version = "*"` dependencies are refused.
- **sources**: crates may only come from crates.io.

### Lint: clippy

Clippy catches common mistakes and unidiomatic code before a reviewer does. With
`-D warnings`, any warning fails the check. It compiles the project, so it reports code
that is mid-edit too.

## What arrives later (milestone M8)

These run in Docker so nobody has to install them. `run.sh` already calls the static
ones when `docker info` succeeds; otherwise each prints `skipped: Docker not running`.
They haven't been exercised yet; M8 verifies them and pins each image to a digest,
because a scanner sees the whole source tree and is a supply-chain target itself.

| Tool | Kind | Looks for |
|---|---|---|
| [Semgrep](https://semgrep.dev) | Static (SAST) | Insecure code patterns in Rust, TypeScript, shell and config |
| [OSV-Scanner](https://google.github.io/osv-scanner/) | Static | Known vulnerabilities in every lockfile, from the OSV database |
| [Trivy](https://trivy.dev) | Static | Vulnerable packages and risky configuration (Dockerfiles, CI) |
| [OWASP ZAP](https://www.zaproxy.org) | Dynamic (DAST) | Missing security headers, cookie flags, injection points, by crawling the app |
| [Nuclei](https://github.com/projectdiscovery/nuclei) | Dynamic | Known misconfigurations and exposures, from community templates |
| [sqlmap](https://sqlmap.org) | Dynamic | SQL injection in request parameters |

**Static** tools read the code without running it. **Dynamic** tools attack a running
app, like an attacker would.

### Dynamic scans only ever target the local app

A dynamic scan sends thousands of malicious requests. Pointed at someone else's server
it is an attack, whatever the intent, and against a production server it can corrupt
data. Koma's dynamic scans only ever target the release build running on this machine
(`benchmarks/serve.sh`, `http://127.0.0.1:8090`) with a throwaway database, never a
deployed environment and never a host you don't own.

## Reading a failure

Open the report named in `summary.md`:

- **gitleaks**: each finding has the file, line, commit and rule. Rotate the secret.
- **cargo audit / cargo deny**: each advisory has an ID (RUSTSEC-YYYY-NNNN), the
  affected versions and the fixed ones; usually `cargo update -p <crate>` is the fix.
  `cargo deny check` without `--hide-inclusion-graph` shows why a crate is in the tree.
  If an advisory doesn't affect us, add it to `ignore` in `deny.toml` with a reason.
- **npm audit**: `npm audit` explains each package; `npm audit fix` applies
  non-breaking updates.
- **clippy**: each lint links to its explanation; `cargo clippy --fix` applies the
  safe suggestions.
