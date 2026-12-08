# Architecture: hardening and quality (0.4.1)

Business rules: [hardening](business-hardening.md) (REQ-083 to REQ-115). Items left for later: [business-later](business-later.md). Decisions with their alternatives: the ADRs ADR-121 to ADR-139 of the architect's notes; this page gives the design.

## Approach

The release adds no feature. It closes the roadmap items that need no owner decision, in three batches, each buildable, testable and committable on its own:

1. Security and data: database TLS in one place, login and registration limits, audit of configuration changes, certificate reload and expiry warnings, Host names, password prompt, orphan purge, supply-chain gate.
2. Robustness: health route and container check, set-up reasons, paged reads, pinned images, shared-database test, Spring Boot 4 fixture, log colours, relocated plugin libraries, plugin certificate authority file, timeout and TLS 1.2 tests.
3. Quality and delivery: CI order and retries, workflow lint, monthly cache key, headless Firefox checks of five pages, TLS test containers, example run, measurements of the quality targets, concurrency test.

## Components

| Component | What changes in 0.4.1 |
|---|---|
| Store (all engines and memory) | one limits operation per key (atomic counter with window and lock); audit events; `ping`; paged reads in Cassandra and DynamoDB; orphan purge at start-up |
| Accounts and sign-in, registration | failure counting per account; registration attempts per connection peer |
| Transport | certificate reload through a swappable certified key; expiry check; Host names from the running settings |
| Application start-up | start-up warnings (database opt-out, certificate expiry); colour only on a terminal |
| Health | `GET /health` (no sign-in) and the `health` command used by the container check |
| Administration | password prompt without echo on a terminal; audit of settings changes from the command line |
| Maven plugin | relocated libraries in the plugin artefact; optional CA certificate file |
| Container | pinned base images by digest; health check |
| CI and tests | advisory and licence gate; actionlint; browser checks; TLS test containers; example run; measurement and concurrency scripts |

No new Rust or Java runtime crate is added except `rpassword` (password prompt). Test and CI tools are listed in the ADRs.

## Data flow of the new checks

- **Sign-in**: a wrong password adds one failure to the account's record; the fifth failure inside 10 minutes locks the account for 15 minutes. A locked account gets the same 401 as a wrong password. A correct sign-in clears the record.
- **Registration**: each attempt counts against the connection's peer address: 10 per hour, then `429 too many requests`. The 409 for a taken name is unchanged.
- **Configuration changes**: each change writes an audit event (who, when, which setting, old and new value). Passwords, tokens and the database URL are recorded as "changed" with no value.
- **Certificate reload**: the new certificate and key are read and checked (they must match); the current one stays on any failure. New handshakes use the new certificate; open connections keep theirs.
- **Health**: `GET /health` asks the store for a cheap read: `200 ok` or `503 unavailable` (also 503 with no database). The container check runs the same request from inside the container, trusting the mounted certificate as the only root.

## Security model (changes)

- Database connections: one TLS rule for every engine and for every Cassandra node; a plain connection to another machine needs the explicit opt-out and then a start-up warning.
- Secrets never reach the audit history, the logs, the set-up reasons or the command line (the password prompt reads from the terminal without echo).
- Limits are stored, so several instances share them. The client address is the connection peer: a forwarded address header is not trusted (no trusted proxy setting in 0.4.1).
- Supply chain: `cargo-deny` checks Rust advisories and licences; `osv-scanner` checks the resolved Maven dependency list (CycloneDX, built by the job); a licence list checks the plugin's Java libraries. Any Rust vulnerability advisory fails the gate; an accepted one needs a reason in `deny.toml`.
- Plugin: the bundled libraries are relocated under a private package, so they cannot clash with Maven's. A certificate authority file is added to the JDK trust store for the plugin's own calls only; the JDK store stays in use.

## Performance and reliability targets

| Target | Value | Measured by |
|---|---|---|
| Broker read p95 | under 200 ms, 1,000 services with 10 versions each | `scripts/measure.sh` |
| Map p95 | under 300 ms, 500 services and 5,000 calls | `scripts/measure.sh` |
| Plugin analysis | under 60 s for 500 classes | `scripts/measure.sh` |
| Sign-in check | one store round trip (assumption) | not measured |
| Health route | under 20 ms with PostgreSQL (assumption) | not measured |
| Concurrent writes (Redis, DynamoDB Local) | no threshold; the retry count and response time are recorded | `scripts/concurrency.sh` |

Measured results are written to [measures](architecture-measures.md) (generated; the scripts overwrite it). The quality targets of [quality](architecture-quality.md) still apply.

Reads of Cassandra and DynamoDB are paged in 500-item pages inside the store; REST responses do not change.

## Build and delivery

- The container image declares a health check; both base images are pinned by digest (the tag stays in a comment for people).
- CI: the container job runs after the Rust and Java jobs; image pulls retry three times; the workflow file is linted; the Maven cache key changes each month; the browser job runs the five pages in headless Firefox (Playwright, not shipped).
- The plugin artefact is shaded (relocation); the Maven repository zip in CI contains the relocated plugin and its libraries.

## Dependencies added in 0.4.1

| Item | Version | Licence | Use |
|---|---|---|---|
| `rpassword` | 7.5.5 | Apache-2.0 (checked at coding time) | password prompt without echo |
| `maven-shade-plugin` | 3.6.2 | Apache-2.0 | relocation of the plugin libraries |
| `cargo-deny` (CI tool) | 0.22.3 | MIT OR Apache-2.0 | advisories and licences |
| `osv-scanner` (CI tool) | pinned at coding time | Apache-2.0 | Maven advisories |
| `license-maven-plugin` (build) | latest 2.x at coding time | Apache-2.0 | third-party licence report |
| Spring Boot 4 BOM (test only) | latest 4.x at coding time | Apache-2.0 | plugin fixture |
| `@playwright/test` (Node, not shipped) | 1.65.x | Apache-2.0 | headless Firefox checks |
| `raven-actions/actionlint` (CI) | pinned by commit | MIT | workflow lint |

All are compatible with GPL-3.0-only; none is in a distributed artefact except `rpassword` (in the broker) and the shade plugin's output (the relocated libraries keep their own licences).

## Postponed and deviations

- Command-line certificate reload is postponed: a separate command-line process cannot change the running listener without a new control channel. The configuration page reloads the certificate.
- The advisory gate is stricter than "high or critical": RustSec entries do not always carry a severity.
- Cassandra TLS container test may be postponed if the runner cannot run it reliably; the postponement would be recorded in the release notes.

## Known limits after 0.4.1

- A login lock can be used to lock out an administrator for 15 minutes.
- Clients behind one proxy or NAT share one registration bucket of 10 per hour.
- Cassandra uses the operating system's root certificates only.
- Certificate reload is an administrator action; there is no automatic watch of the files.

## 1.0.1 (planned): sign-in limits, trusted proxies, set-up token

Business rules: REQ-155, REQ-156 ([certificates and sign-in](business-certificates.md)), REQ-089 ([hardening](business-hardening.md)). Decisions ADR-187 to ADR-189.

- Sign-in lock (REQ-084, REQ-155, ADR-188): an administrator account is never locked by the account rule. Every sign-in attempt also counts on the key `signin-address:<client address>` with the REQ-084 rule (5 failed attempts in 10 minutes, then 15 minutes refused); a refused address is refused for every account, administrators included. Same tally table in every engine; no migration.
- Client address (ADR-189, REQ-156): `trusted_proxies` in the settings file (IP addresses, empty by default; edited on the configuration page, effective at the next start). `X-Forwarded-For` is read only when the peer is in the list: the client address is the rightmost entry that is not trusted. Used by the registration limit (REQ-094) and the sign-in address limit.
- Set-up token (REQ-089, ADR-187): the launch token is never in the arguments of the browser opener or in the environment. It reaches the set-up page through `setup-open.html`, a page in the settings folder that redirects to the broker with the token in the fragment (owner decision, ADR-187); the page is owner-only (`0600` on Unix, ACL on Windows) and removed when the broker stops.
- Risk: behind a proxy that is not in the list, all clients share one address, and 5 failed sign-ins from any of them refuse that address for 15 minutes; the configuration page states this next to the list.
- Tests: an administrator is never locked by the account rule; an address is refused for everyone after 5 failures; forwarded addresses honoured only from a trusted peer; registrations through a trusted proxy from 11 addresses all succeed; the opener arguments contain no token.

## Security checks (1.1.0, planned)

Decisions ADR-213 to ADR-216 (batch 2 of 1.1.0).

- Advisory and licence gate (REQ-088, REQ-173): `cargo deny check advisories licenses` already runs in CI, with the OSV scanner on the Java dependency list and the Java licence check. 1.1.0 adds `yanked = "deny"` in `deny.toml`, so a locked yanked crate fails the gate. Vulnerability advisories fail whatever their severity; maintenance notices stay out (`unmaintained = "none"`, not a security advisory).
- Workflow lint (REQ-108): `actionlint` already runs in CI; the `build` and `release` jobs need it and the advisory job, so a broken workflow stops the release.
- One TLS crypto provider (REQ-179): `ring`, as ADR-181 decided. The AWS SDK is built without its default HTTPS client so that `aws-lc-rs` leaves the dependency tree; the check is the dependency tree of the broker.
- DynamoDB endpoint (REQ-174): a remote plain HTTP endpoint is refused at set-up and at start-up unless the REQ-071 opt-out is set; loopback is accepted.
- MCP Host names (REQ-175): `/mcp` accepts the Host names of the HTTPS listener (REQ-093) and refuses others with the answer of the other routes.
