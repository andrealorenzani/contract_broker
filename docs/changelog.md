# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 1.0.3 — 2026-12-07 23:56 +0000
- Workflow: while developing only the specific tests of a change are run; the whole suite runs after the last documentation step and before every commit, fixed and repeated until it passes.
- Workflow: builds and tests run under a memory limit (`scripts/limited.sh`, 7 GB), so a runaway process is stopped alone.

## 1.0.2 — 2026-12-07 23:31 +0000
- Security: `serde_json` upgraded to 1.0.157 for advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650.
- Fixed: the broker refuses an uploaded document nested too deeply to be read back, instead of accepting it.
- Fixed: the README statement about plain HTTP is corrected (plain HTTP is accepted only to the loopback address, and it is off by default until the operator switches it on).

## 1.0.1 — 2026-12-07 01:08 +0000
- Added: code of 1.0.1 (237 Rust tests and 132 Java tests pass; Rust line coverage 96.1%, Java line coverage 88.0%, feature coverage 100%): certificate form and renewal on the configuration page with reload, `--force` re-issues an expired or expiring authority with the same key and name, a key file readable by others stops the start, Windows protected key ACL, plain HTTP only to `127.0.0.1` and off by default, set-up token in an owner-only `setup-open.html`, trusted proxies and a per-address sign-in limit, administrators not locked by the account rule, reload route `POST /api/v1/admin/certificates/reload`, Camel 3 standalone, Camel YAML routes and `camel-ahc` analysis, Kotlin compiled classes, comma list for `caCertificate`, Gradle plugin and shared `contract-runner` module, outage declared through MCP (`declare_outage`), republished contracts under the same version number (REQ-159).
- Changed: business requirements of 1.0.1: REQ-149 to REQ-166 (certificates and sign-in, API versions, Camel YAML and Camel 3 analysis, Gradle and Kotlin, MCP outage) and rewrites of REQ-044, REQ-045, REQ-089, REQ-091, REQ-123, REQ-138, REQ-145 and REQ-148; new documents `docs/business-certificates.md`, `docs/business-versions.md` and `docs/business-build-tools.md`.
- Changed: architecture for 1.0.1 (decisions ADR-182 to ADR-201): certificate API under `/api/v1/admin/certificates` (status, make, renewal, reload, `ca.crt` download; `ca.key` is never served) with renewal that keeps the authority key; Windows protected key ACL and a container rule for the key-file check; the set-up token in a local owner-only page `setup-open.html` so the browser opener gets only a file path; administrators not locked by the account rule, a per-address sign-in limit and a trusted proxy list; API versions read from the path; a repeated publication writes only a change (digest columns, migrations 0008 PostgreSQL and 0005 MySQL and SQLite); Camel YAML, Camel 3 standalone and camel-ahc analysis; a shared runner module under the Maven plugin and a Gradle plugin (Groovy and Kotlin scripts, Maven Central only) with Kotlin metadata; outage declared over MCP.
- Fixed: documents of 1.0.1: the Gradle usage section (task and extension names as in the sources, `contractBrokerPublish`, `contractBrokerVerify`, `contractBroker`) and the key-file rules of REQ-149 and REQ-150 (Windows owner-only access, Docker Desktop bind mounts) in the limitations and the architecture pages; the Windows tests run only in CI and have not been executed yet.
