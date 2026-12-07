# Architect plan 0.4.1 (hardening: security and data, robustness, quality and delivery)

Human doc: [hardening](../docs/architecture-hardening.md). ADRs: ADR-121 to ADR-139 in `ai-docs/architecture.md`.
Business: REQ-083 to REQ-115 in `docs/business-hardening.md` (all planned). Deferred items: `docs/business-later.md`.
Mode: unattended PLAN (no questions asked; every open point took the safe, reversible default and is recorded below as [TECHNICAL]).

## Approach

Three batches, each buildable, testable and committable on its own. The Principal Engineer makes one commit per batch once that batch's code and tests are written (rule 9: one human-readable line, no push unless the user asks), so interrupted work keeps its finished batches. Rule 7 still holds: the quality suite runs once, at the end of the development; a failure found then is fixed in a later commit of the same development. Order by priority: batch 1 security and data, batch 2 robustness, batch 3 quality, CI and usability. Full suite runs once per batch by the Principal Engineer only at the end of the development (rule 7); the batch boundaries are for the interruption case: a batch whose REQs are all done and tested is complete even if the next batch is not started.

Current code facts used (verified by read-only grep at PLAN time):
- The launcher runs the broker in-process (`src/launcher.rs`, `Control::new`); nothing spawns a child process (`Command::new` absent in `src`). The set-up token travels in the URL fragment only.
- Logging is initialised once in `src/app.rs` (`tracing_subscriber::fmt()`, default ANSI).
- `admin user add` and `set-password` read the password from `input` (first line) in `src/admin.rs` (`read_password`); no terminal prompt exists.
- The Host check (`src/transport.rs`, `check_host`) accepts only the listener address names.
- Peer address is known per connection for the plain listener (`plain_router(router, address, peer)`).
- Cassandra TLS is set per session (`SessionBuilder::tls_context`, `src/store/kv/cassandra.rs`); the native roots only are loaded.
- KV compare-and-set retry loop: `src/store/kv/mod.rs` (`change`, around line 409); DynamoDB retry classification around line 368.
- History event kinds: `EventKind` in `src/store/history.rs` (Set, Clear, Outage); no audit kind exists.
- No health route exists (`/api/v1` nest and root routes in `src/api.rs`).
- `x509-parser` is already a dependency (certificate expiry needs no new crate).
- `rcgen`, `tokio-rustls`, `rustls` with `tls12` in dev-dependencies (TLS 1.2 refusal test is possible).

## Components touched (Rust `contract_broker`)

| Module | Change | Batch |
|---|---|---|
| `store` (traits, all engines, memory) | new `limits` operations (atomic counter with window and lock), new `audit` events, `ping`, paged reads in `kv::cassandra` and `kv::dynamodb`, orphan purge at start-up, rate-limit rows swept with orphans | 1, 2 |
| `store::kv::mod` | CAS retry counter (`AtomicU64`, read by the concurrency test) | 3 |
| `account`, `auth`, `api` (sign-in, registration) | per-account failure counting and lock; per-peer registration limit | 1 |
| `admin` | `set-password` / `user add` prompt on a terminal (rpassword); audit of CLI setting changes | 1 |
| `settings`, `api::settings` routes, `web` settings page | audit of configuration changes; running setting `allowed_hosts`; set-up page reason text; hide memory engine off loopback; `tls` reload form; certificate expiry status | 1, 2 |
| `transport` | `ResolvesServerCert` over a swappable certified key (reload); expiry check; `check_host` reads running `allowed_hosts`; header timeout and TLS 1.2 tests | 1, 2 |
| `app` | start-up warnings (database opt-out, certificate expiry), orphan purge, ANSI only on a terminal | 1, 2 |
| `health` (new small module) and `main.rs` subcommand `health` | `GET /health` route (no sign-in) and `contract_broker health` for the container check | 2 |
| `store::provision` / `settings::database` | one TLS rule function for every engine (REQ-085) and its tests | 1 |

Java (`java/`):

| Module | Change | Batch |
|---|---|---|
| `contract-maven-plugin` | CA certificate file option (REQ-105); shade with relocation (REQ-104) | 2 |
| `contract-analysis` / `contract-core` | only if the Spring Boot 4 fixture shows a Jackson 3 gap (REQ-102) | 2 |
| `contract-maven-plugin` tests | CA file tests with a JDK `HttpServer` over HTTPS (test certificate made at test time) | 2 |

Repository and CI:

| Path | Change | Batch |
|---|---|---|
| `Dockerfile` | digest pins of both base images (REQ-100), `HEALTHCHECK` (REQ-096) | 2 |
| `deny.toml` (new, repository root) | advisories and licence allow-list for Rust (REQ-088) | 1 |
| `java/licence-allowed.txt` (new) and `scripts/licence-check.sh` (new) | Java licence allow-list read from the third-party report (REQ-088) | 1 |
| `.github/workflows/build.yml` | advisory job, container `needs` (REQ-106), pull retry (REQ-107), actionlint job (REQ-108), month cache key (REQ-109), browser job (REQ-110), TLS test services (REQ-112) | 1, 3 |
| `tests/browser/` (new, Node, Playwright, not shipped) | headless Firefox checks of five pages (REQ-110) | 3 |
| `scripts/example-run.sh` (new) | REQ-113 | 3 |
| `scripts/measure.sh` (new) and `docs/architecture-measures.md` (generated) | REQ-114 | 3 |
| `scripts/concurrency.sh` (new) | runs the ignored concurrency test of REQ-115 and writes its numbers to `docs/architecture-measures.md` | 3 |

## Ordered steps for the Principal Engineer

### Batch 1: security and data (REQ-083, 084, 085, 086, 087, 088, 089, 090, 091 page part, 092, 093, 094)

1. TLS rule in one place (REQ-085, REQ-086, ADR-138): one function `connection_tls(engine, address, opt_out) -> TlsRule` used by every engine's connect path (`store::provision`, the settings reader and each engine's `connect`); Cassandra uses the same rule for the session and asserts that discovered nodes use the session TLS (scylla applies one TLS context to all connections; verify by test with a fake node list if the driver allows, otherwise by a unit test on the builder options). Start-up warning when the opt-out is set (REQ-086), text names "not encrypted". Tests: one per engine (refused plain to a remote name without opt-out; allowed with opt-out and warning produced), REQ-085, REQ-086.
2. Limits (REQ-084, REQ-094): trait `Limits` in `store`: `hit(key: &str, window: Duration, limit: u32, now) -> Result<Hit>` where `Hit` is `Allowed | Refused`, and `record_failure(key, now, policy)` / `is_locked(key, now)` / `clear(key)` for sign-in. Choose the simplest: one record per key `(window_start, count, locked_until)`; per engine one atomic step (SQL: row lock in a transaction, sqlite `BEGIN IMMEDIATE`; Redis: Lua script; DynamoDB: conditional update; Cassandra: LWT `IF`; memory: mutex). Keys: `login:<username>` (5 failures inside 10 min locks 15 min; a successful sign-in clears it; a locked account gets the same 401 as a wrong password and a `warn` log line names the account, never a password) and `register:<peer address>` (10 per hour, then 429 `too many requests`; 409 unchanged). Peer = connection peer (ADR-122). Tests: REQ-084 (5 wrong then correct refused for 15 min via a fake clock; same 401 body), REQ-094 (10 ok, 11th 429, 409 still 409 for a taken name), engine conformance suite gets the `Limits` cases.
3. Audit of configuration changes (REQ-090): `store::audit` with `AuditEvent { time, actor, kind: Setting | TeamRemoved | ServiceReassigned, subject, old, new }`; secrets (database password and URL, tokens, passwords) are recorded as `changed` with no values; SQL table `audit_events` (migration per SQL engine), KV family `audit/<time-ordered id>` (uuid v7, as history). Written by the configuration routes, the CLI settings path, team removal and reassignment, in the same transaction as the change where the engine allows (SQL) and right after on KV (documented). Read through the history page, filter by kind. Tests: conformance suite (every engine) plus REQ-090 API tests (secret never in the event).
4. Certificate reload (REQ-091, page only): `transport::Reloadable` implements `rustls::server::ResolvesServerCert` over `std::sync::RwLock<Arc<CertifiedKey>>`; `POST /api/v1/admin/tls/reload` (admin, session, CSRF); the file is parsed and checked (pair match, key mode) before the swap; failure keeps the current certificate and returns the reason. Tests: reload succeeds and new handshakes get the new certificate; a broken file keeps the old one (REQ-091). The command-line form is postponed (ADR-125).
5. Expiry (REQ-092): `transport::expiry(cert) -> Days` via `x509-parser` on the leaf certificate at start-up and at each reload; `warn` below 30 days, `error` when expired; start continues. Shown on the configuration page status (no secret). Tests: certificates made at test time with 10 days, 60 days and expired.
6. Host names (REQ-093): running setting `server.allowedHosts` (comma list, validated: host names only, no port, no wildcard), stored in the settings file and read per request through the shared running settings; empty means today's rule (listener address names). Tests: default refuses a proxy name, listed name accepted, unlisted refused; change applies without restart (REQ-093).
7. The initial administrator and the set-up route are unaffected by steps 2 and 4.
8. Shared secret surfaces (REQ-083, REQ-089): `admin user set-password` and `admin user add` prompt with `rpassword` (no echo) when stdin is a terminal; otherwise the first line of stdin as today (ADR-123). REQ-089: the launcher is in-process; add a test that the token is absent from `std::env::args` and from any child process (none) and that the URL fragment is the only carrier; no code change expected.
9. Orphan purge (REQ-087): at start-up, after migration, delete document and chunk rows (SQL) and chunk keys (KV) of publications that no stored service version refers to; rate-limit rows past their window and lock are swept in the same pass. Idempotent; runs under a start-up lock on PostgreSQL and MySQL (`GET_LOCK` / advisory lock) so two instances do not race (ties to batch 2 REQ-101). Tests: conformance case with a failed publication, a referenced one kept.
10. Supply chain (REQ-088): `deny.toml` with `[advisories] vulnerability = "deny"` (ADR-130) and `[licenses] allow` = MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Zlib, CC0-1.0, MPL-2.0, OpenSSL only where the crate needs it (check the list against `cargo tree` at coding time); CI job `advisories` runs `cargo deny check advisories licenses` (cargo-deny 0.22.x, pinned by version). Java: CI step `osv-scanner` on `java/pom.xml` (pinned release) and `scripts/licence-check.sh` reading the `license-maven-plugin` aggregate report and failing on a licence not in `java/licence-allowed.txt`. The first run may show existing advisories: the PE fixes the dependency or records an ignore with a reason in `deny.toml` (never silently).

### Batch 2: robustness (REQ-095, 096, 097, 098, 099, 100, 101, 102, 103, 104, 105, 111)

11. Health (REQ-095, ADR-128): `GET /health` outside `/api/v1`, no sign-in, body `ok` or `unavailable`; 200 when `Store::ping` succeeds, 503 otherwise (also 503 without a database); allowed on the plain token listener for any peer (answers nothing else). `Store::ping` per engine: `SELECT 1`, Redis `PING`, DynamoDB `DescribeTable` of the broker's table, Cassandra `SELECT release_version FROM system.local`, memory always ok. Tests: 200 with memory, 503 with the database absent, 503 with a stopped engine (fake store), no sign-in needed.
12. Container check (REQ-096, ADR-128): `contract_broker health` subcommand: reads the listen address and the TLS certificate path from the environment, connects to the loopback address, trusts the mounted certificate as the only root (no verification skip), GET `/health`, exit 0 on 200. `Dockerfile`: `HEALTHCHECK CMD ["<binary path>", "health"]` (the PE reads the path from the Dockerfile). Tests: unit test of the argument parsing; integration test against a test listener.
13. Set-up reason (REQ-097): the set-up test maps each driver error class to a short reason (`authentication failed`, `host unreachable`, `timeout`, `database does not exist`, `TLS refused`, other) and never a password, token or connection string; the raw text is logged at `debug` with secrets removed by the existing cleaning. Tests: one per class with fake errors.
14. Memory engine off non-loopback (REQ-098): the set-up and settings pages do not offer `memory` when the listen address is not loopback (same rule as the server refusal in ADR-091). Tests: page content with a non-loopback listen address.
15. Paged reads (REQ-099): Cassandra `query_iter` (page size 500) and DynamoDB paginator (`Limit` 500, `LastEvaluatedKey`); the store trait returns the same vectors, so REST responses do not change. Tests: a conformance test with more than one page (500 + 1 items) on Cassandra and DynamoDB Local.
16. Pinned base images (REQ-100, ADR-129): `FROM rust:1-bookworm@sha256:<digest>` and `FROM gcr.io/distroless/cc-debian12:nonroot@sha256:<digest>`; digests read at coding time with `docker buildx imagetools inspect` by the PE and written with the date in a Dockerfile comment; the tag stays for humans.
17. Two instances (REQ-101): the test starts two broker instances (two listeners) on one PostgreSQL (testcontainers); a publish through A is read through B; both start with migrations and the orphan purge. Also check there is no in-process cache of services (the map and the MCP service are stateless; if a cache exists, remove it).
18. Plugin Spring Boot 4 (REQ-102, ADR-134): a fixture project in `java/contract-analysis/src/test/` using Spring Boot 4 BOM (test scope, latest 4.x at coding time) with Jackson 3 (`tools.jackson` databind) and `@JsonProperty` from `com.fasterxml.jackson.annotation` (annotations keep that package in Jackson 3; the PE verifies on the fixture). Expected: endpoints and call definitions as for the Spring Boot 3 fixture.
19. Log colour (REQ-103, ADR-131): `with_ansi(std::io::stderr().is_terminal())` in `app.rs`; tests: writer is not a terminal in tests so no colour codes (the test captures output into a buffer).
20. Plugin relocation (REQ-104, ADR-132): maven-shade-plugin 3.6.2 in `java/contract-maven-plugin` only (`package` phase, `shade` goal), relocation of every bundled package (`org.objectweb.asm`, `com.fasterxml`, `io.swagger`, `org.yaml`, and the others the `dependency:tree` lists) to `name.andrealorenzani.contractbroker.shaded.<package>`; Maven API stays `provided`. Test: a Maven build of `example/consumer` (or a plugin-only Maven build in CI) with the plugin; a unit test that the shaded jar has no `org/objectweb/asm` entry. Java coverage excludes nothing new.
21. Plugin CA file (REQ-105, ADR-133): option `contractbroker.caCertificate` (env `CONTRACTBROKER_CA_CERTIFICATE`), PEM or DER file; loaded with `CertificateFactory`; a `KeyStore` of the default JDK trust store plus the file; `SSLContext` passed to the `HttpClient` builder of `contract-broker-client`. Refused with an error when the file is missing or holds no certificate. Tests: JDK `HttpServer` over HTTPS with a certificate made at test time: accepted with the CA file, refused without it (REQ-105).
22. Header timeout and TLS 1.2 (REQ-111): test that a connection which sends no request header is closed after the configured header timeout (the test passes a short timeout; the production value stays 30 s); a rustls client limited to TLS 1.2 is refused. Existing `transport` tests extended.

### Batch 3: quality, CI and usability (REQ-106, 107, 108, 109, 110, 112, 113, 114, 115)

23. CI order (REQ-106): container job `needs: [check, java]`. Pull retry (REQ-107): a step before tests pulls each test image in a loop of three attempts with a pause of 10 s. Actionlint (REQ-108): job `workflow-lint` with the action `raven-actions/actionlint` pinned by commit SHA (PE reads the SHA). Maven cache key (REQ-109): `maven-<os>-<yyyy-mm>-<hash of java/**/pom.xml>` (month from `date +%Y-%m`).
24. Browser checks (REQ-110, ADR-135): `tests/browser/` with `package.json` (`@playwright/test` 1.65.x, Apache-2.0, latest at coding time), one spec per page (configuration, set-up, map, API, history): page errors (`pageerror`, console `error`) fail the run; each field the batch-1 and batch-2 pages added must exist (named selectors). The broker runs with the memory engine on loopback and plain HTTP (ADR-091, ADR-100). CI job `browser`: `npx playwright install --with-deps firefox` then `npx playwright test --project=firefox`. Not part of `cargo` or `mvn`.
25. TLS test containers (REQ-112, ADR-139): rcgen certificate in a temp directory; MySQL (`--ssl-cert`, `--ssl-key`, `--require-secure-transport` on the TLS container), Redis (`--tls-port 6380 --port 0`, `--tls-cert-file`, `--tls-key-file`, `--tls-ca-cert-file`), Cassandra (`cassandra.yaml` with `server_encryption_options` mounted). Each engine has a plain test and a TLS test. If the Cassandra TLS container cannot be made reliable on the runner, the PE postpones that single test with a reason in the plan's Future work (not silently dropped).
26. Example run (REQ-113, no ADR, a plain script): `scripts/example-run.sh` builds the plugin (`mvn -q install` into a scratch local repository), starts the broker in the memory engine on loopback, runs the producer, runs the consumer's verify and fails unless the consumer reports the producer's contract. Scratch files in a new temp directory.
27. Measurements (REQ-114, ADR-137): `scripts/measure.sh` starts PostgreSQL in Docker, loads 1,000 services with 10 versions (read p95, target under 200 ms), 500 services and 5,000 calls (map, target under 300 ms p95), generates 500 classes with `javac` into a temp directory and times the plugin analysis (target under 60 s); writes `docs/architecture-measures.md`; exit 1 when a target is missed.
28. Concurrency (REQ-115, ADR-137): `#[ignore]` integration test `tests/concurrency.rs` performs N simultaneous writes against Redis and DynamoDB Local; the KV retry counter (step 29) and the response times are printed as JSON; `scripts/concurrency.sh` runs it with `--ignored --nocapture` and appends the numbers to `docs/architecture-measures.md`. No threshold.
29. Retry counter: `AtomicU64` in `store::kv::mod` incremented by each compare-and-set retry; read only by the test (no route, no log at info).

## Security targets (0.4.1)

- Sign-in: 5 failures per account in 10 minutes lock it for 15 minutes; answer identical to a wrong password (401).
- Registration: 10 attempts per peer address per hour, then 429; no header (X-Forwarded-For) decides the address (ADR-122).
- Database connections: TLS by one rule for every engine and every Cassandra node; plain only by opt-out, and then a start-up warning (REQ-085, REQ-086).
- Secrets: no password, token, session or database URL in the audit history, the logs or the set-up reasons (REQ-090, REQ-097).
- Certificates: reload keeps the old one on any failure; expiry warnings at start-up and on the page (REQ-091, REQ-092).
- Supply chain: advisory and licence gate in CI for Rust and Java (REQ-088).
- Process list: no secret on any command line (REQ-089).

## NFR targets (0.4.1, assumptions, not measured until batch 3 measures them)

- Login check adds one store round trip per sign-in; under 10 ms on the reference PostgreSQL (assumption).
- Health route: under 20 ms with PostgreSQL (assumption); no caching (a stuck store must show at once).
- Paged reads: 500 items per store page; one page round trip per 500 items (assumption).
- Map 500 services and 5,000 calls: p95 under 300 ms (0.2.0 target, measured by REQ-114).
- Broker read p95 under 200 ms for 1,000 services with 10 versions (0.0.1 target, measured by REQ-114).
- Plugin analysis under 60 s for 500 classes (0.0.1 target, measured by REQ-114).
- Concurrency: no threshold (REQ-115); the retry count is the observed number.

## Crates (0.4.1)

| Crate | Version | Licence | Use | Reason |
|---|---|---|---|---|
| rpassword | 7.5.5 | Apache-2.0 (check with `cargo metadata` at coding time) | console password without echo (ADR-123) | small, maintained, no unsafe in the broker's code; alternative: termios by hand (unsafe, platform code) |
| x509-parser | 0.18.1 (already) | MIT OR Apache-2.0 | certificate expiry | already in the tree |
| rustls, tokio-rustls, rcgen | existing | existing | reload resolver, TLS tests | no new crate |
| cargo-deny (tool, CI only) | 0.22.3 | MIT OR Apache-2.0 | advisories and licences | the Rust tool of record for both checks; alternative `cargo-audit` (advisories only) |
| osv-scanner (tool, CI only) | pinned release at coding time | Apache-2.0 | Maven advisories | no account needed (OWASP dependency-check needs an NVD key) |
| license-maven-plugin (Maven, build only) | latest 2.x at coding time | Apache-2.0 | third-party licence report | reads the dependency licences of the plugin artefact |
| maven-shade-plugin | 3.6.2 | Apache-2.0 | relocation of the plugin libraries (ADR-132) | the standard shading tool |
| Spring Boot 4 BOM (test) | latest 4.x at coding time | Apache-2.0 | fixture (ADR-134) | test only |
| @playwright/test (Node, not shipped) | 1.65.x | Apache-2.0 | headless Firefox checks (ADR-135) | maintained, reports page errors |
| raven-actions/actionlint (CI) | pinned by SHA | MIT | workflow lint (REQ-108) | pinned action of the linter |

Rejected: `cargo-audit` alone (no licence check); OWASP dependency-check (NVD key); Selenium (Firefox script errors not captured); a Firefox screenshot (no DOM checks); `tower-governor` or other rate-limit crates (store-backed counters are needed to share limits across instances, ADR-121); a second TLS stack; `secrecy` (already rejected in 0.1.0).

## Decisions taken without the owner (safe defaults, [TECHNICAL], all recorded as ADRs)

ADR-121 to ADR-139 in `ai-docs/architecture.md`. The business notes already took the defaults on limits, health, certificate reload and pinning (docs/business-hardening.md, "Decisions (defaults taken, MINOR)"). Added here: the CLI reload is postponed; the advisory gate is stricter than the requirement's wording (any RustSec vulnerability fails); the browser stack uses Node and Playwright in CI only.

## Risks (for later)

- Shared limits: a login lock can be used to lock out the administrator for 15 minutes (business known limitation).
- Registration limit per connection peer: clients behind one NAT or one reverse proxy share one bucket of 10 per hour.
- Cassandra TLS uses the native roots only (`rustls-native-certs`): an internal certificate authority for Cassandra is refused until the trust set is configurable (future work).
- TLS rule on Cassandra discovered nodes depends on the driver applying the session TLS to every node (verified by test in step 1; if not, the rule is applied per node by the PE and the risk closed).
- Orphan purge on start-up of a large database may take time: measured by REQ-114 only for reads; the purge is not measured (assumption: under 5 s for 10,000 publications).
- Relocation changes the plugin artefact: a consumer that imported a bundled library directly from the plugin's classpath breaks (no such use is documented).
- Playwright adds Node to CI (dev only); the Firefox version of the runner follows Playwright's pinned build.
- The `Limits` operations add one write per failed sign-in and per registration: fine at the expected volume, a hot spot on a single account name under attack (accepted).
- Binary size and build time grow with the rpassword and health code: negligible; the AWS SDK remains the main size driver (0.3.0 risk, unchanged).

## Postponed or deviating from the requirements (with reasons)

- REQ-091, command-line form of the certificate reload: postponed. A separate command-line process cannot change the running listener; the choice is between a Unix signal and a local control route, and a control route is a new surface. The configuration page does the reload; the command line reports the page's route. Future work.
- REQ-088, severity: the requirement names high and critical; RustSec entries do not always carry a severity, so every vulnerability advisory fails the gate (stricter). An accepted advisory is recorded with its reason in `deny.toml`.
- REQ-114, "the quality document": the numbers go to `docs/architecture-measures.md`, a generated sub-document linked from `docs/architecture-quality.md`.
- REQ-112, Cassandra TLS container: postponed only if it cannot be made reliable on the runner (step 25).

## Future work (technical debt and follow-ups)

- Command-line certificate reload (above).
- A trusted-proxy setting for the registration limit and any client address (X-Forwarded-For), with its own threat model.
- Configurable trust roots for Cassandra and for the Java plugin's database access (native roots only today).
- Redis cluster and multi-node Cassandra stay out (business-later).
- Measurement of the orphan purge and of the Playwright run time on CI (first run values go to the release notes).
