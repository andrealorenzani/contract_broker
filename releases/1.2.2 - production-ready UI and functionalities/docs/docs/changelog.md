# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 1.2.2 — 2026-12-09 00:17 +0000
### Release 1.2.2 — production-ready UI and functionalities
Since 0.6.1 (releases 1.0.1 to 1.2.2): the new interface with side menus, six Configuration areas, History areas and service and API pages; fault severity and description; certificates and sign-in; the analysis of Camel, Gradle and Kotlin projects; encrypted transport by default; faster and more reliable test runs; retention, paging and external APIs in bulk; and this release's consolidation of the code and the documents.

- Changed: Rust library updates in `Cargo.toml` and `Cargo.lock`: aws-config 1.14.0, aws-sdk-dynamodb 1.143.0, hyper-util 0.1.22, rand 0.10.5, rcgen 0.14.12, rmcp 3.13.0; Java build dependencies and plugin versions in `java/pom.xml` moved to their latest releases.
- Changed: the store modules are split with the code moved unchanged (ADR-242): the shared SQL text in `src/store/sql_common/` and the `KvStore` traits in `src/store/kv/store/`; the behaviour and the module graph are the same.
- Changed: the documents are consolidated: compacted and cleaned for the release, with duplicates removed and the known limitations kept in one place.
- Changed: the serde, serde_core and serde_derive libraries moved from 1.0.229, which was yanked from crates.io, to 1.0.230 (`Cargo.lock`).
- Fixed: the project page tests pass during a release: while the newest snapshot in `releases/` is the current version, the page may name the previous release (`tests/project_page.rs`, page timeline); the open item of `docs/problems.md` is closed.

## 1.2.1 — 2026-12-08 21:59 +0000
- Changed: requirements REQ-194 (Java tests pass on the default JDK, including JDK 26 early access, with Java 17 bytecode) and REQ-195 (faster full test suite, no test removed or weakened) are built; the Gradle 8.11.1 test uses JDK 21 only when the default JDK is 24 or later. The final gate is faster with no test removed or skipped: the 1.2.0 steps summed to about 763 s; the 1.2.1 steps summed to about 353 s when timed one by one, and a whole run took 555 s on a busy machine. The stale "planned" wording of REQ-179 is fixed (it stays postponed).
- Changed: architecture of 1.2.1 (ADR-238 to ADR-241): the Gradle 8.11.1 test build runs on JDK 21 (`CONTRACTBROKER_TEST_JDK21_HOME`) only when the default JDK is 24 or later, nothing is skipped; the Java suite runs on the default JDK; the Rust suite runs once in the final gate (the duplicate `cargo test` run is dropped); test speed changes are kept only with measured gains, and no test is removed.
- Workflow: the final test suite runs the Rust tests once, inside the coverage run; the Java step needs an installed JDK 21 only when the default JDK is 24 or later; the workflow clone check passes again.

## 1.2.0 — 2026-12-08 19:21 +0000
- Changed: requirements REQ-182 to REQ-193 are built: the service page clean-up, the API reference buttons, external providers declared in bulk or treated as external, `Add external API` in the API menu, retention and list paging.
- Added: the service page clean-up: a test badge (grey for "No test results"), report a service as faulty, the last five runs and the full run list in grouped sections; the API reference buttons; `Add external API` in the API menu; external providers declared in bulk or treated as external; any writer can import definitions in the UI.
- Added: retention of verification runs and audit history, off by default; when on, it also deletes old failed runs.
- Added: paging of the REST and configuration lists.
- Changed: the `undeclaredProvider` build option is retired: it is ignored with a warning, and a misspelled provider name now passes.
- Changed: architecture of the 1.2.0 requirements (ADR-221 to ADR-237): the service page clean-up, retention of verification runs and audit history (off by default), paging of the lists, external APIs in bulk, and the Swagger 2.0 and OpenAPI 3 import on the broker from the browser, with a grey test badge for "No test results".

## 1.1.0 — 2026-12-08 01:11 +0000
- Added: a side menu on each top-menu entry that has several areas; the Configuration menu has six areas (teams, users, running settings, database, start-up settings, certificates); History has one area per kind of history, with `/history` redirecting to the outages area; a service page with a fault form, a verification area and the links to its map, API, history and team; a view-only API reference page.
- Added: fault severity (`WARNING`, `HIGH` or `CRITICAL`, `HIGH` by default) and a description of up to 500 characters, in the REST API, MCP, the command line (`admin fault list` shows both) and the map, where the severity is a badge and the description is in the side panel.
- Added: the response type and fields are recorded for HttpClient 5, `camel-http` and `camel-ahc` calls where the code gives a response type.
- Added: each database engine is an optional cargo feature of the broker; the default build includes all of them.
- Security: a broker reached over the network refuses MCP clients unless the name or address they use is an accepted host name; a database endpoint that is not loopback must use HTTPS.
- Changed: the examples use HTTPS on the broker's default port and trust its certificate through the CA certificate setting.
- Changed: a signed-out visit to the configuration page goes to the sign-in page.
- Fixed: a locked crate version that was yanked is replaced; two flaky tests are deterministic; the Java coverage figure covers all modules together.
- Changed: planned scope of the interface and checks: the Configuration menu opens six separate areas (teams, users, running settings, database, start-up settings, certificates), every top-menu entry has its own page, a service page opens from the map, the API page and the team page, faults carry a severity and a description, the API page shows a Swagger-style reference, and the dependency and workflow checks, the examples' HTTPS defaults, the container build and the project page's generated tables are added (REQ-167 to REQ-181, REQ-088, REQ-108).
- Changed: architecture of 1.1.0 (ADR-202 to ADR-220): the design of the new pages and of the Swagger-style API reference served by the broker itself, the security checks and the single TLS crypto provider rule, the dependency and workflow checks, the build-tool, container and project page designs.
- Workflow: the release clean-up runs before the tag, and the splash picture source is kept during the clean-up.
- Workflow: continuous integration checks the dependencies for advisories and licences and lints the workflow file; the project page libraries table and timeline are produced by `scripts/page-data.py` from the build files and the changelog.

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
