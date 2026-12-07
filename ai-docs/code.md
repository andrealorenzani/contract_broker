# Code notes (AI)

## Index of human docs (managed)

- docs/code-architecture.md § Code: module architecture — L1-7 (7 lines)
- docs/code-architecture.md § Broker: module dependencies — L8-101 (94 lines)
- docs/code-architecture.md § Broker: storage — L102-125 (24 lines)
- docs/code-architecture.md § Broker: a request from the network to the database — L126-152 (27 lines)
- docs/code-architecture.md § Broker: tasks and shared state — L153-171 (19 lines)
- docs/code-architecture.md § Maven plugin: module dependencies — L172-184 (13 lines)
- docs/code-architecture.md § Maven plugin: the publish and verify flow — L185-200 (16 lines)
- docs/code-broker.md § Code: broker — L1-4 (4 lines)
- docs/code-broker.md § Modules — L5-28 (24 lines)
- docs/code-broker.md § Running — L29-53 (25 lines)
- docs/code-broker.md § Transport — L54-61 (8 lines)
- docs/code-broker.md § The certificate command — L62-69 (8 lines)
- docs/code-broker.md § Health — L70-73 (4 lines)
- docs/code-broker.md § Container — L74-83 (10 lines)
- docs/code-broker.md § Accounts — L84-87 (4 lines)
- docs/code-broker.md § Administration — L88-107 (20 lines)
- docs/code-broker.md § REST API — L108-132 (25 lines)
- docs/code-broker.md § Main patterns — L133-142 (10 lines)
- docs/code-index.md § Code index — L1-7 (7 lines)
- docs/code-index.md § Broker (Rust) — L8-33 (26 lines)
- docs/code-index.md § Storage (Rust) — L34-43 (10 lines)
- docs/code-index.md § Maven plugin (Java) — L44-57 (14 lines)
- docs/code-index.md § Delivery and project files — L58-64 (7 lines)
- docs/code-libraries.md § Code: Camel, HttpClient 5, Retrofit and local HTTPS — L1-4 (4 lines)
- docs/code-libraries.md § Where each model is registered — L5-16 (12 lines)
- docs/code-libraries.md § Camel — L17-28 (12 lines)
- docs/code-libraries.md § Which projects are accepted — L29-37 (9 lines)
- docs/code-libraries.md § Camel XML routes — L38-46 (9 lines)
- docs/code-libraries.md § Provider of an XML file — L47-50 (4 lines)
- docs/code-libraries.md § Test libraries — L51-54 (4 lines)
- docs/code-libraries.md § Skip switches of the goals (confirmed from the plugin sources) — L55-69 (15 lines)
- docs/code-libraries.md § HTTP and HTTPS on localhost — L70-78 (9 lines)
- docs/code-libraries.md § Tests — L79-95 (17 lines)
- docs/code.md § Code — L1-4 (4 lines)
- docs/code.md § Sub-documents — L5-16 (12 lines)
- docs/code.md § Layout — L17-34 (18 lines)
- docs/code.md § Requirements to build and test — L35-41 (7 lines)
- docs/code.md § Commands — L42-63 (22 lines)
- docs/code.md § Maven downloads in CI — L64-71 (8 lines)
- docs/code.md § Conventions — L72-79 (8 lines)
- docs/code.md § Testing approach — L80-90 (11 lines)
- docs/code-pages.md § Code: splash screen, project page and community files — L1-4 (4 lines)
- docs/code-pages.md § Splash screen — L5-15 (11 lines)
- docs/code-pages.md § Project page — L16-24 (9 lines)
- docs/code-pages.md § Community files — L25-27 (3 lines)
- docs/code-plugin.md § Code: Maven plugin — L1-4 (4 lines)
- docs/code-plugin.md § Modules — L5-14 (10 lines)
- docs/code-plugin.md § Using the plugin — L15-63 (49 lines)
- docs/code-plugin.md § Packaged libraries and Spring Boot 4 — L64-67 (4 lines)
- docs/code-plugin.md § Severity — L68-71 (4 lines)
- docs/code-plugin.md § Registration — L72-75 (4 lines)
- docs/code-plugin.md § Aliases — L76-79 (4 lines)
- docs/code-plugin.md § What verify checks — L80-89 (10 lines)
- docs/code-plugin.md § How the analysis works — L90-98 (9 lines)
- docs/code-plugin.md § Limits of the analysis — L99-105 (7 lines)
- docs/code-plugin.md § Comparison rules — L106-108 (3 lines)
- docs/code-security.md § Code: limits, audit history, certificates and clean-up — L1-2 (2 lines)
- docs/code-security.md § Limits on sign-in and registration — L3-6 (4 lines)
- docs/code-security.md § Audit history — L7-10 (4 lines)
- docs/code-security.md § Certificates and host names — L11-14 (4 lines)
- docs/code-security.md § Database TLS — L15-18 (4 lines)
- docs/code-security.md § Clean-up at start-up — L19-22 (4 lines)
- docs/code-security.md § Supply chain — L23-25 (3 lines)
- docs/code-start.md § Code: start, settings, map and MCP — L1-4 (4 lines)
- docs/code-start.md § Starting the broker — L5-10 (6 lines)
- docs/code-start.md § Settings — L11-17 (7 lines)
- docs/code-start.md § Running without a database — L18-23 (6 lines)
- docs/code-start.md § Aliases, map and faults — L24-30 (7 lines)
- docs/code-start.md § MCP — L31-34 (4 lines)
- docs/code-start.md § Example and publishing — L35-38 (4 lines)
- docs/code-storage.md § Code: database engines, outages and history — L1-4 (4 lines)
- docs/code-storage.md § Engines — L5-19 (15 lines)
- docs/code-storage.md § Owner check, removal and reassignment — L20-26 (7 lines)
- docs/code-storage.md § Key-value rules — L27-36 (10 lines)
- docs/code-storage.md § What is not atomic on the key-value engines — L37-52 (16 lines)
- docs/code-storage.md § Settings and addresses — L53-80 (28 lines)
- docs/code-storage.md § Outages and history — L81-87 (7 lines)
- docs/code-storage.md § Tests — L88-90 (3 lines)

Refresh with `scripts/doc-index.sh docs/code*.md`.

## Sub-documents (ai-docs)

- ai-docs/code-reqs.md — requirement -> test files (generated from `// covers:`).
- ai-docs/code-history.md — decisions, deviations and proofs per version (0.1.1 .. 0.6.1 release).

## State (0.6.1 release consolidation)

REQ-001..148 implemented; suite numbers in the last section. Module map and flows: docs/code-index.md, docs/code-architecture.md (mermaid; the dependency table there was made with a perl pass over `use crate::` lines per file, test modules cut; `scripts/module-deps.sh` misses multi-line `use crate::{...}` imports and reports far fewer edges; inline `crate::transport::crypto_provider()` calls in `health` and `store/kv/{redis,cassandra}` count as edges too).

## Patterns and why: broker

- Store traits with `impl Future + Send` (no async-trait); handlers generic over S; `Broker` = Store + AdminStore + AccountStore + MapStore + HistoryStore + SecurityStore. `Backend` forwards every trait (`forward!`) to the current `AnyStore`.
- Body read by hand (`to_bytes`) after the checks: refused writes never buffer; 413 = LengthLimitError. Limits 10 MiB token writes, 4 KiB account, 16 KiB admin.
- Session write order: authenticate -> check_csrf -> require(right) -> body. Admin handlers start with `reader`/`writer` (api/admin.rs). Sign-in/register also need JSON content type and matching Origin (`check_same_site`).
- CSRF token = base64(SHA-256("contract-broker csrf:" + session token)); compared as digests (ADR-044).
- Races: `lock_team` (FOR UPDATE) for every team write; `change_account` locks enabled admins; `create_session` takes FOR SHARE on the user with the verified hash; `change_password` is conditional on the old hash. KV: `KvBackend::transact` guarded by `meta/*` versions.
- Argon2 only through `Passwords` (semaphore, permit moved into `spawn_blocking`). DUMMY_HASH params must equal the crate default (test checks).
- Transport: HTTP/1 only so the header timeout covers the first byte; slot acquired before accept; TLS 1.3 only; plain listener = IPv4 127.0.0.1 only, non-loopback peers closed at accept (`admits_plain`); PEM/parse errors replaced (could echo key lines).
- TLS crypto: one function, `transport::crypto_provider()` (ring), used by the server config, `certificate.rs`, `health.rs`, redis (`install_default`), cassandra and the TLS tests. rustls 0.23.48 deprecated `ring::default_provider` (no post-quantum kx); the `#[allow(deprecated)]` lives only there. aws-lc-rs is already linked (via aws-smithy), so a switch costs no new crate but changes the key exchange: owner/architect decision.
- One active token per team: partial unique index `api_tokens_active` (REQ-030).
- No `Debug` on NewToken, Credentials, NewSession, bodies with passwords; DatabaseUrl redacted. Never hand `DatabaseStatus` to a template or JSON: use `DatabaseView`.
- Settings: env is a map passed in (`Context`), never read inside; `Context::use_default_pair` resolves `tls/broker.{crt,key}` (not in `resolve`).

## Patterns and why: plugin

- Analysis: own CFG worklist interpreter over immutable `Obj` snapshots in a per-state heap; merge differing values -> `Value::Unknown`; MAX_VISITS 40; helper depth 3 (`Engine.HELPER_DEPTH`).
- `Observations.select`: per call site prefer view with response, then depth 0; parametric failures of methods with callers are dropped unless nothing else remains.
- Constants never type a parameter (schema `{}`), to avoid false type breaks.
- External file precedence: `externalSwaggers` entry beats the broker file (`VerifyRunner.checkDeclaredFiles`); unusable file = BROKEN_CONTRACT problem, no fallback. `ExternalFile.read` shared with publish.
- SchemaCompatibility: shared step budget 20000 (self-referring oneOf was exponential).

## Conventions

SPDX header on every .rs/.java (also build.rs, app.js, Dockerfile). `// covers: REQ-NNN` above tests. No unsafe. Comments say why. Log lines never contain secrets; the bootstrap message must not contain the word "password" (test).

## Test strategy

- Rust: `tests/broker` = one binary; `support::server()` shares one postgres:17-alpine container through `Weak`, one database per test. `support::{App, Browser}`: `signed_in(name, role)`, `browse` (cookie + CSRF), `request` (exact headers). Transport tests use real sockets, rcgen certs in temp dirs, short `Limits`; no sleeps except bounded "must still wait" timeouts.
- `tests/store_conformance`: every engine in its container (GenericImage, removed on drop; a timeout kill of cargo leaves them behind); `engines::CASSANDRA_ENV` (also used by tls.rs) adds `JVM_EXTRA_OPTS=-Dcassandra.skip_wait_for_gossip_to_settle=0 -Dcassandra.ring_delay_ms=0`: CQL ready in ~6 s instead of ~60 s (measured with `docker run`, 2 runs). TLS clients for Redis/Cassandra run as child processes with `SSL_CERT_FILE`.
- Text tests: delivery.rs (Dockerfile, .dockerignore, build.yml), ui.rs (app.js vs templates), project_page.rs, community_files.rs, usage_steps.rs, page_pictures.rs (png).
- Ignored measurement tests: tests/measure.rs, tests/concurrency.rs (share containers.rs by `#[path]`: a new `pub` item there must be used by all three crates or clippy fails on dead code).
- Java: `analysis.testing.FixtureProject` (in `contract-analysis/src/fixtures/java`, test source of analysis and plugin by build-helper) compiles text fixtures with javax.tools; surefire `useManifestOnlyJar=false`. FakeBroker = JDK HttpServer. Shared wire fixture `java/contract-core/src/test/resources/client-definition.json` is read by `src/definitions.rs` tests.
- Browser specs (tests/browser, Playwright Firefox): a new spec must set the splash as shown (pages.spec.js beforeEach) or the modal blocks clicks.
- Per-test timing: `RUSTC_BOOTSTRAP=1 cargo test --test broker -- -Z unstable-options --report-time` (rebuilds everything: costly). Under full parallel load `transport::the_service_starts_only_with_a_safe_listener` takes ~32 s, alone 3.5 s: CPU contention (Argon2), not a slow test.

## Gotchas

- Local Java: JAVA_HOME = ~/.sdkman/candidates/java/21-tem (default JDK 26-ea). `scripts/java-coverage.sh` runs `clean verify`.
- Disk: `target/` can reach 36+ GB; use `CARGO_INCREMENTAL=0`, `cargo clean` when short. Docker here is a snap: bind mounts from /tmp are invisible (use volumes or `with_copy_to`).
- Migrations: 0001 must never change (sqlx checksums). SQL engines: never use the pool while a transaction is held (SQLite has one connection). MySQL/SQLite times are BIGINT microseconds.
- A new compiled-in directory must be added to the Dockerfile, .dockerignore and delivery.rs. Base image digests: Dockerfile and delivery.rs together.
- New admin route: add it to `routes()` in broker/config_page.rs (rights and CSRF matrix) and to app.js. A new route must be classified in transport.rs `every_route_of_the_broker_is_classified...`.
- CSP: read pages `script-src 'self'; img-src 'self'`; any test counting scripts must count the splash script (ui.rs 2, broker/web.rs 1).
- `splash_changes` reads the changelog: a version bump needs its changelog entry before `cargo test`.
- provision::open and `Command::Serve` are boxed (2 MiB test stacks overflowed). Never rebuild MySqlConnectOptions from `to_url_lossy`. PostgreSQL connects to `hostaddr`.
- Two rustls providers are linked (ring, aws-lc-rs): always pass `transport::crypto_provider()` or install it.
- The CLI test helper must copy `ServeArgs` into `Context.flags`. `run_with` future is not Send (dyn Read): tests use `join!`.
- Cassandra behind NAT/containers must advertise an address the client can reach (CASSANDRA_BROADCAST_RPC_ADDRESS).
- swagger-compat-spec-parser excluded in contract-core. Every POM needs the parent version of our group. Axum routes use the same param name per position (`{service}`).
- Page: before the first release it says `No release exists yet`; project_page.rs then forbids release links; after a release it requires `/releases/download/v` links and `for release <version>`.
- app.js: never set `disabled = false` on all fields; `[hidden]` needs the style.css rule.

## Known debt and limits

- Accounts never deleted; lists not paginated; verification findings, runs and the broken-contract archive never purged.
- HTTP/1.1 only; base images pinned by digest but not auto-updated; logs carry ANSI codes only on a terminal.
- REQ-089 open point: the set-up URL with its token is an argument of the browser opener (visible to local users while it runs).
- `admin user set-password` reads a piped line (prompt only on a terminal).
- External providers without a POM file: verify uses the broker file of this service AND version only; a POM file for a provider no call targets is not read by verify.
- Analysis: no meta-annotations, no virtual dispatch through interfaces, WebClient `BodyInserters` and OkHttp bodies untyped, `@ConfigurationProperties` lists/maps unread, Kotlin untested; Camel YAML DSL, data formats and `BindingMode` not read; Camel default method guess (GET, POST with a body step).
- Validator: request media types other than first/JSON ignored; enum values and nullability not compared; cookies ignored.
- `check_from_db`/`Status::from_db` fall back on unknown column text (role falls back to untrusted).
- KV: lists read whole (pages of 500), SQL KV-style list reads unpaged; DynamoDB Local under 50 writers p95 about 4 s (shared meta record); DynamoDB with real AWS and TLS to MySQL/Redis/Cassandra on real services untested.
- Page pictures quantised to 200 colours; the Libraries table is regenerated by hand (no script).
- `src/store/sql_common.rs` (1745 lines, included by mysql.rs and sqlite.rs) and `src/store/kv/store.rs` (1644) are the largest modules; a split by store trait would read better, not done (no behaviour gain, high churn).
- Flaky once each, not reproduced: Cassandra conformance `concurrent replacements` under load; `accounts::the_initial_administrator_must_change_its_password_first` (thread-local log capture under load).
- testcontainers 0.27.3 (pinned by testcontainers-modules 0.15.0).
- cargo deny: duplicates warnings only (base64, digest, getrandom, hashbrown, rand, sha1, syn, windows-sys ...), all transitive.

## Libraries (0.6.1 release)

- Updated (Cargo.lock): 30 packages, among them rustls 0.23.46 -> 0.23.48, rcgen 0.14.10 -> 0.14.11, redis 1.8.3 -> 1.8.4, serde_json 1.0.154 -> 1.0.156, sha2 0.11.2 -> 0.11.3 and pin-project-lite 0.2.18 -> 0.2.19 (both yanked versions gone; `cargo deny check`: advisories, bans, licenses, sources ok), http 1.5.0 -> 1.6.0, cc 1.11.3 -> 1.13.0. Manifest minimums raised for rcgen, redis, rustls (both tables), serde_json, sha2. Every other direct dependency is already at its newest release.
- Cost: rustls 0.23.48 deprecates `ring::default_provider` -> `transport::crypto_provider` (one allow, 9 call sites now one). No other code change.
- Java: junit 5.14.4 -> 5.14.5, maven-plugin-tools 3.15.2 -> 3.16.0 (versions-maven-plugin 2.18.0 display-property-updates); every build plugin is at its newest version; jackson 2.23.0 newest.
- Estimates (not adopted): rustls aws-lc-rs provider (already linked, adds X25519MLKEM768; changes the key exchange -> decision); `cargo-nextest` for CI (runs test binaries in parallel: the broker binary ~40 s and conformance would overlap; tool only, no code change; adopt when CI time matters); splitting sql_common.rs (no new crate). No new runtime library is worth adding now.

## Suite (0.6.1 release)

Green on 2026-12-06: fmt, clippy (-D warnings), test, coverage, java, feature. Rust 218 tests passed (94 unit, 91 broker, 11 conformance, 11 project_page, 5 community_files, 3 page_pictures, 3 usage_steps) + 4 ignored (2 measurement, 2 TLS child clients); line coverage 96.4%. Java 120 tests, line coverage 93.0%. Features 144/144.
`cargo test` wall time (binaries built, 8 cores): 143 s before -> 82 s after (store_conformance 100.8 s -> 57.1 s, broker 38.3 s -> 20.2 s, the latter mostly lower load). Coverage run 362 s; Java `clean verify` 61 s.
