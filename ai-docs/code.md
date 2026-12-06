# Code notes (AI)

## Index of human docs (managed)

- docs/code-broker.md § Code: broker — L1-4 (4 lines)
- docs/code-broker.md § Modules — L5-25 (21 lines)
- docs/code-broker.md § Running — L26-50 (25 lines)
- docs/code-broker.md § Transport — L51-58 (8 lines)
- docs/code-broker.md § The certificate command — L59-66 (8 lines)
- docs/code-broker.md § Health — L67-70 (4 lines)
- docs/code-broker.md § Container — L71-80 (10 lines)
- docs/code-broker.md § Accounts — L81-84 (4 lines)
- docs/code-broker.md § Administration — L85-104 (20 lines)
- docs/code-broker.md § REST API — L105-129 (25 lines)
- docs/code-broker.md § Main patterns — L130-139 (10 lines)
- docs/code-camel-xml.md § Code: standalone Camel 4 and Camel XML routes (0.6.0) — L1-4 (4 lines)
- docs/code-camel-xml.md § Which projects are accepted — L5-13 (9 lines)
- docs/code-camel-xml.md § XML routes — L14-22 (9 lines)
- docs/code-camel-xml.md § Provider of an XML file — L23-26 (4 lines)
- docs/code-camel-xml.md § Tests — L27-34 (8 lines)
- docs/code-libraries.md § Code: Camel, HttpClient 5, Retrofit and local HTTPS (0.5.0) — L1-4 (4 lines)
- docs/code-libraries.md § Where each model is registered — L5-16 (12 lines)
- docs/code-libraries.md § Camel — L17-28 (12 lines)
- docs/code-libraries.md § Test libraries — L29-32 (4 lines)
- docs/code-libraries.md § Skip switches of the goals (confirmed from the plugin sources) — L33-47 (15 lines)
- docs/code-libraries.md § HTTP and HTTPS on localhost (REQ-123, 0.6.1) — L48-56 (9 lines)
- docs/code-libraries.md § Tests — L57-69 (13 lines)
- docs/code-pages.md § Code: splash screen, project page and community files (0.6.0) — L1-4 (4 lines)
- docs/code-pages.md § Splash screen — L5-15 (11 lines)
- docs/code-pages.md § Project page — L16-23 (8 lines)
- docs/code-pages.md § Community files — L24-26 (3 lines)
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
- docs/code.md § Code — L1-4 (4 lines)
- docs/code.md § Sub-documents — L5-15 (11 lines)
- docs/code.md § Layout — L16-33 (18 lines)
- docs/code.md § Requirements to build and test — L34-40 (7 lines)
- docs/code.md § Commands — L41-62 (22 lines)
- docs/code.md § Maven downloads in CI — L63-70 (8 lines)
- docs/code.md § Conventions — L71-78 (8 lines)
- docs/code.md § Testing approach — L79-88 (10 lines)

Refresh with `scripts/doc-index.sh docs/code*.md`.

## State (0.2.0)

REQ-001..061 implemented (see the 0.2.0 section). At 0.1.0: REQ-001..045. Suite green: Rust 77 tests (35 unit, 42 integration), line coverage 98.1; Java 92.9; features 45/45. Image built and smoke-tested locally (37 MB, HTTPS, TLS 1.2 refused, clean SIGTERM); never pushed: the `container` job is unproven until the first `v*` tag.

## CI and Maven (0.1.1)

- Suite at 0.1.1: green, Rust 78 tests (35 unit, 43 integration), line coverage 98.1; Java 92.9; features 45/45.

- Failure fixed: run on ddfa9be, java job, BOM imports got HTTP 429 from Central. Cause of the full re-download: setup-java `cache: maven` keys on the POM hash, has no restore-keys, saves only on success.
- Now: `actions/cache` restore/save (SHA pinned) + `java/ci-settings.xml` (profile repo `google-maven-central` before central; not a `<mirror>`, so Central is the fallback) + `MAVEN_OPTS` retry count 5.
- Verified with fake 429/404 servers on 3.9.10 and 3.10.1 (runner image 20261116 has 3.10.1): retry property is `aether.connector.http.*` (resolver 1.9) vs `aether.transport.http.*` (2.0), each ignores the other; defaults already retry 429/503 3 times, 5 s linear; do not lower `intervalMax` (default 5 min bounds Retry-After).
- Test: `broker/delivery.rs` `the_maven_mirror_and_retries_belong_to_the_ci_build_only` (no REQ).
- Unproven until a real run: mirror and cache from the runner. `container` job pulls Docker Hub images and has no retry (never run).

## Module map

Rust `src/`: lib.rs, main.rs (wiring; stdin/stdout passed in) | app (bootstrap, serve, run) | config (Cli, ServeArgs, RuntimeSettings, AdminCommand/UserCommand) | transport (prepare -> Mode, serve, Limits) | model (name_type!, Username, Role) | store/mod (Store, AdminStore, Broker, records) + store/accounts (AccountStore) | store/postgres/{mod,accounts}.rs (all SQL) | auth | account (policy, Passwords, DUMMY_HASH) | session (cookie, CSRF, authenticate, Session::require) | rights (allows) | definitions | resolve | api.rs (router, token routes, read_body) + api/{account,admin}.rs | web (read pages, gate `refusal`) | ui (login/config, static) | admin (CLI) | error (ApiError). migrations/0001_init, 0002_accounts (embedded, build.rs tracks). templates/, static/{app.js,style.css} (include_str!). Dockerfile + whitelist .dockerignore.
Tests `tests/broker/{main,support,store,api,web,admin,accounts,config_page,transport,delivery}.rs`.

Java `java/`: contract-annotations (ContractProvider) | contract-core (Json, model records, check/{Report, ContractValidator, SchemaCompatibility, PathTemplate, References}, openapi/OpenApiReader) | contract-broker-client (BrokerClient, BrokerAddress, 2 exceptions) | contract-analysis (ProjectAnalyzer, ProjectClasses, Annotations, ApplicationConfig, TypeRef, SchemaBuilder, Mappings, EndpointExtractor; clients/{ClientAnalyzer, Engine, Interpreter, State, Value, Obj, Frame, Invocation, Observations, Injection, Provider, Proxies, InterfaceClients, UrlResolver, *Model}) | contract-maven-plugin (AbstractContractMojo, PublishMojo/VerifyMojo -> PublishRunner/VerifyRunner, Settings, Build, BranchDetector).

## Patterns and why: broker

- Store traits with `impl Future + Send` (no async-trait); handlers generic over S; `Broker` = Store + AdminStore + AccountStore.
- Body read by hand (`to_bytes`) after the checks: refused writes never buffer; 413 = LengthLimitError. Limits 10 MiB token writes, 4 KiB account, 16 KiB admin.
- Session write order: authenticate -> check_csrf -> require(right) (gate before right) -> body. Admin handlers must start with `reader`/`writer` (api/admin.rs).
- CSRF token = base64(SHA-256("contract-broker csrf:" + session token)): returnable by GET /session while only its digest is stored. Compared as digests with `==` (ADR-044).
- Sign-in/register also need JSON content type and matching Origin (`check_same_site`): no login CSRF.
- Races: `lock_team` (FOR UPDATE, not removed) for every team write; `change_account` locks enabled admins; `create_session` takes FOR SHARE on user with the verified hash; `change_password` is conditional on the old hash.
- Argon2 only through `Passwords`; the permit moves into the blocking closure. DUMMY_HASH params must equal the crate default (test checks).
- Transport: HTTP/1 only (hyper-util auto builder `http1_only`) so the header timeout covers the first byte; slot acquired before accept; TLS13 only via builder (the `tls12` feature is compiled in by sqlx); plain mode re-checks loopback in `serve`; PEM/parse errors replaced (could echo key lines).
- One active token per team: partial unique index `api_tokens_active` (REQ-030).
- No `Debug` on NewToken, Credentials, NewSession, request bodies with passwords; DatabaseUrl redacted.

## Patterns and why: plugin

- Analysis: own CFG worklist interpreter over immutable `Obj` snapshots in a per-state heap; merge differing values -> `Value::Unknown`; MAX_VISITS 40; helper depth 3 (`Engine.HELPER_DEPTH`).
- `Observations.select`: per call site prefer view with response, then depth 0; parametric failures of methods with callers are dropped unless nothing else remains.
- Constants never type a parameter (schema `{}`), to avoid false type breaks.
- External file precedence: `externalSwaggers` entry beats the broker file (`VerifyRunner.checkDeclaredFiles`, before any broker call; counterpartVersion "POM file"); unusable file = BROKEN_CONTRACT problem, mode applies, no fallback; finding text keeps the declared path only. `ExternalFile.read` is shared with publish.
- SchemaCompatibility: shared step budget 20000 (self-referring oneOf was exponential).

## Conventions

SPDX header on every .rs/.java (also build.rs, app.js, Dockerfile). `// covers: REQ-NNN` above tests. No unsafe. Comments say why. Log lines never contain secrets; the bootstrap message must not contain the word "password" (test).

## Test strategy

Rust: one integration binary; `support::server()` shares one postgres:17-alpine container through `Weak` (removed when the last user drops), one database per test. `support::{App, Browser}`: `signed_in(name, role)`, `browse` (cookie + CSRF), `request` (exact headers). Transport tests use real sockets, rcgen certs in temp dirs, short `Limits`; no sleeps except bounded "must still wait" timeouts. delivery.rs parses Dockerfile/.dockerignore/build.yml as text. ui.rs tests tie app.js to the templates. Java: `analysis.testing.FixtureProject` (in `contract-analysis/src/fixtures/java`, added as test source to analysis and plugin by build-helper 3.8.0) compiles text fixtures with javax.tools; surefire `useManifestOnlyJar=false`. FakeBroker = JDK HttpServer. Shared wire fixture `java/contract-core/src/test/resources/client-definition.json` is included by `src/definitions.rs` tests.

## Requirement -> tests

- 001,002: definitions.rs, broker/{store,api}; ClientDefinitionJsonTest
- 003,005: broker/store; 006: broker/api; 008: store, api
- 007: web.rs (escape), broker/web (pages, gate)
- 004: broker/api, BrokerClientTest, PublishMojoTest; 030: broker/{admin,api,config_page}, ConfigurationTest; 031: admin, api, config_page
- 009: broker/{store,api}, OpenApiReaderTest, BrokerClientTest, PublishMojoTest
- 010,011: PublishMojoTest, BrokerClientTest, EndpointExtractorTest
- 012,013,014: {RestTemplate,FluentClient,OtherLibraries}AnalysisTest, ClientDefinitionJsonTest
- 015,016,017: ConfigurationTest, PublishMojoTest, BrokerClientTest
- 018,019,023,024,026: VerifyMojoTest, ReportTest, BrokerClientTest
- 020,021,022: ContractValidatorTest, broker/api, VerifyMojoTest; 025: ContractValidatorTest
- 027: OtherLibrariesAnalysisTest (marker file), VerifyMojoTest; 028: analysis tests
- 029: QualityGateTest; 032: model.rs, PublishMojoTest
- 033: model.rs, broker/accounts; 034: account.rs, admin.rs, broker/accounts
- 035: model.rs, session.rs, broker/{accounts,admin,config_page}; 036: rights.rs, broker/{accounts,web,config_page}
- 037: broker/{accounts,admin}; 038: session.rs, broker/{accounts,web}
- 039: ui.rs, config.rs, broker/{admin,config_page,web}; 040: rights.rs, session.rs, broker/{config_page,web}
- 041: broker/delivery; 042: broker/delivery (text of the workflow only)
- 043: transport.rs, config.rs, broker/transport; 044: transport.rs, broker/{transport,delivery}
- 045: session.rs, transport.rs, broker/{accounts,transport}, BrokerClientTest

## Known debt and limits

- Accounts are never deleted.
- Browser checks are Firefox only (Safari with the Secure cookie on loopback HTTP unchecked). GHCR push and package visibility unverified.
- HTTP/1.1 only; certificate reload needs restart; base images pinned by tag.
- `admin user set-password` echoes if typed on a terminal (meant to be piped).
- Lists not paginated (users and teams included); verification findings and runs never purged; no health route.
- Logs carry ANSI colour codes also in the container.
- External providers without a POM file: verify uses the broker file of this service AND version only.
- A POM file for a provider no call targets is not read by verify (publish still reads it).
- Analysis: no meta-annotations, no virtual dispatch through interfaces, client interfaces/controllers only from project classes, WebClient `BodyInserters` and OkHttp bodies untyped, `@ConfigurationProperties` lists/maps unread, Kotlin untested, `@ConfigurationProperties` on @Bean methods unsupported.
- Validator: request media types other than first/JSON ignored; enum values and nullability not compared; cookies ignored.
- Rust: `check_from_db`/`Status::from_db` fall back on unknown column text (role falls back to untrusted).
- Dependencies: testcontainers 0.27.3 (modules 0.15.0 pins it).

## Gotchas

- Local Java: JAVA_HOME = a JDK 21 under ~/.sdkman (default JDK 26-ea). `scripts/java-coverage.sh` runs `clean verify`.
- The migration 0001 must never change (sqlx checksums).
- A new compiled-in directory must be added to the Dockerfile, .dockerignore and delivery.rs.
- New admin route: add it to `routes()` in broker/config_page.rs (rights and CSRF matrix) and to app.js.
- Docker here is a snap: bind mounts from /tmp are invisible to containers (use volumes).
- swagger-compat-spec-parser excluded in contract-core. `scripts/pom-version.py`: every POM needs the parent version of our group. Axum routes use the same param name per position (`{service}`). Docker tests pull postgres:17-alpine.

## 0.2.0

Suite green: Rust 102 tests (45 unit, 57 integration), line coverage 96.7; Java 92.9; features 61/61.

Modules: settings (+tests) | control | launcher (Opener trait; tests inject one) | map (pure) | mcp (rmcp 3, stateless) | transport/local_cert | store/{backend,map} + store/postgres/map | api/{map,setup} | templates setup, map.
Patterns: `Backend` forwards every store trait (`forward!`), `NoDatabase` when empty; `require_database` guards /api/v1 and /mcp. Name/alias namespace: advisory lock + `ensure_service` (409 NameTaken). `app::serve(listener, AppState, timeout, Mode, shutdown)`. `run_with` future is not Send (dyn Read): tests use `join!`. Env is a map passed in (`Context`), never read inside.
Database visibility (REQ-048): never hand `DatabaseStatus` to a template or JSON; use `DatabaseView` (`session::database_view`, or `DatabaseView::of(status, signed_in)` after a checked session). Anonymous JSON is exactly `{"database":{"connected":bool}}` (ADR-085). Signed-in-only reason and `setupRequired: true` are unreachable over HTTP (sessions need the database).
Tests: broker/{setup,map}.rs, settings/tests.rs, delivery.rs (060, 061), ServiceNameAnalysisTest.
REQ -> tests: 046 setup.rs, local_cert; 047,048 setup.rs, ui.rs (048: anonymous vs signed-in); 049 setup.rs; 050 setup.rs, config.rs; 051,052 settings, setup.rs; 053 map.rs, ServiceNameAnalysisTest, PublishMojoTest; 054 map.rs, VerifyMojoTest; 055-058 map.rs, broker/map.rs; 059 broker/map.rs; 060,061 delivery.rs.
Debt: set-up page no longer shows why the saved database failed (log only); map p95 unmeasured; launch URL visible in the process list; plain-mode Host check may refuse a reverse proxy keeping the public Host.

## 0.3.0 (REQ-062..070: engines, outages, history)

Modules: model (Engine, DatabaseName, Severity) | settings/database (DatabaseSettings, DatabaseConfig{Url, Fields(Box)}) | store/{engine (AnyStore), provision, history, mysql, sqlite, sql_common.rs (included by both), kv/{mod,store,memory,redis,dynamodb,cassandra}} | map (affected) | api/history | templates/history.html. Migrations per dialect in migrations/{postgres,mysql,sqlite}. ContractProvider.severity -> analysis `clients/Provider` -> `Call.severity` (omitted when null).

Rules and gotchas:
- SQL engines: never use the pool while a transaction is held (SQLite has one connection).
- MySQL/SQLite: times are BIGINT microseconds; the bootstrap/namespace lock is a row of `locks`; session expiry uses the broker clock.
- KV: `meta/{teams,accounts,names,run_seq}` aggregates changed by CAS; chunks from 300 000 bytes.
- Cassandra behind NAT/containers must advertise an address the client can reach (tests set CASSANDRA_BROADCAST_RPC_ADDRESS).
- The CLI test helper must copy `ServeArgs` into `Context.flags` (run_with does not read them from the command).
- Two rustls providers are compiled (ring, aws-lc-rs): always pass the provider or install it.

TLS for addresses (ADR-090): `DatabaseConfig::{Url, UnencryptedUrl}`; opt-out `--database-allow-unencrypted` / `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED`. All rules in store/provision.rs (`postgres_url`, `mysql_url`, `check_redis_url`, DynamoDB interceptor `EncryptedOnly`). Gotchas: PostgreSQL connects to `hostaddr` (URL or PGHOSTADDR; no getter, read from the URL with `url`); do not use `to_url_lossy` (can panic). `PgStore::connect(url)` is test-only and applies no TLS rule: production goes through `provision::open`.

Tests: tests/store_conformance/{main,behaviour,engines,containers} (all engines, containers via GenericImage, removed on drop; a timeout kill of cargo leaves them behind); broker/outage.rs (outage, history API and page, CLI, set-up).
REQ -> tests: 062 store_conformance, settings/tests, model, kv/tests, provision.rs; 063 store_conformance, broker/outage; 064 conformance, broker/outage, ui.rs; 065,066 map.rs, broker/outage; 067 map.rs, model.rs, SeverityAnalysisTest; 068 definitions.rs, broker/outage, ClientDefinitionJsonTest, SeverityAnalysisTest, PublishMojoTest; 069,070 store_conformance, broker/outage; 071 provision.rs, settings/tests, ui.rs (set-up checkbox).

Debt: no start-up sweep of orphan KV chunks; KV lists are read whole, SQL KV-style list reads unpaged; the settings page always lists memory (the server refuses it on non-loopback); set-up "test" prepares the Cassandra keyspace and DynamoDB table; DynamoDB with real AWS and TLS to MySQL/Redis/Cassandra untested.

Suite at 0.3.0: green, Rust 128 tests (60 unit, 61 integration, 7 conformance), line coverage 96.6; Java 92.9; features 71/71. Docker image builds (checked locally, then removed).

## 0.4.0 (REQ-015..080 rewritten/new: registration, teams, API page, listeners)

Modules new: api/{teams,endpoints}; templates teams, team, api, account; migrations postgres/0005_owners, {mysql,sqlite}/0002_owners; tests broker/teams.rs, store_conformance/migration.rs.
Rules:
- Owner = services.team_id (SQL) / Service.team then Name.team (KV). Set by `Store::register` and `AdminStore::assign_service` only; `remove_team` deletes the services. `auth::authorize` is only a fast refusal: the store re-checks inside the write (StoreError Unknown("token") 401, Unknown("service") 404, NotOwner 403). Writes never create services (`set_alias` without token excepted). KV `Team.grants` exists only for `adopt_grants`.
- SQL: `writing(tx, token)` locks team then token, then `lock_service`; register/remove also take the namespace lock after the team. Removal archives failed runs into `broken_archive` (migrations 0006/0003).
- KV: every dependent write is one `KvBackend::transact(Vec<Op>)` guarded by the versions of `meta/teams` and `meta/names` (`permit` returns the guards). Owner lives in `meta/names` only. `remove_team` = one transaction (teams, names marked `removing`, `meta/archived`) then `sweep` (each delete guarded by `while_removing`). New write paths must use `Changes`/`apply`, never `update` after a check.
- Cassandra: transactional collections share partition `core` (`is_core`, `place`); a conditional batch cannot cross partitions; core deletes are `IF EXISTS`; `adopt_layout` (called by provision::open, not by test) moves 0.3.0 records.
- DynamoDB: `TransactionCanceled` by condition/conflict -> false (retry); needs `ConditionCheckItem`.
- Race tests: `kv/tests::Racing` (change slipped in before the transaction), `Stopping`, store_conformance/{behaviour::races,transactions}.
- Broken-contract history = live runs + archive (`history::merge_runs`), cursor = run id.
- Rights `RemoveTeams` (writer, admin), `AssignServices` (admin). Team page is scripted only for administrators.
- A new route must be listed in transport.rs `every_route_of_the_broker_is_classified...` (OPEN / ALSO_OPEN) and, if a remote read, in REMOTE_API.
- app.js: never set `disabled = false` on all fields (hidden ones get validated and block the submit); `[hidden]` needs the style.css rule because `label`/`form` set display.
- `auth::authorize`: unknown service 404, not owned 403. `Store::register` -> Registered|Owned|OtherTeam; alias/name clash = NameTaken.
- transport::plain_router(router, listen address, peer IP): loopback -> Host check; else `open_to_other_machines` allow-list (REMOTE_API + /mcp), 403 https_required, Cookie stripped. A new REST read route must be added to REMOTE_API.
- app::run_service: second plain listener via try_join + watch; memory store refused if any listener is non-loopback.
- Dockerfile keeps cert ENV paths; plain in a container = set both variables empty.
- Menu: every page template has `menu: web::Menu`; app.js element ids are checked by ui.rs tests.
- Plugin: BrokerClient.register first in VerifyRunner (only with token) and PublishRunner; BrokerAddress.isPlainToAnotherMachine -> warning; allowInsecureHttp deprecated, ignored.
- Examples have no skip property; CI example job passes -Dcontractbroker.skip=true.
REQ -> tests: 015 ConfigurationTest, BrokerClientTest; 030,050 broker/{admin,config_page,setup}; 031,072 store_conformance/{behaviour,migration}, kv/tests, broker/{teams,store}, mojo tests; 036,039,078,079 broker/{teams,config_page,setup}; 041,080 broker/delivery; 043-045 transport.rs, broker/{teams,transport}; 051 settings/tests, broker/{setup,transport}; 073 broker/teams; 074,075 ui.rs, broker/teams; 076,077 api/endpoints.rs, broker/teams, ui.rs.
Browser check (manual): Firefox headless driven over WebDriver BiDi (node WebSocket, profile under ~/snap/firefox/common): sign-in, password change, menu, map filters, click to API, config sections.
REQ -> tests (removal, assignment): 036 rights.rs, broker/config_page; 081 kv/tests, store_conformance/behaviour (removal_and_reassignment, races), broker/{teams,admin}, ui.rs; 082 same plus config.rs.
Debt: script behaviour beyond tests/browser only checked as text (ui.rs); CSP blocks /favicon.ico (console noise); the archive is never deleted and its team name is not exposed; no team event log; KV and SQL grant backfill differ.

## 0.4.1 (REQ-083..115; plan ai-docs/architecture-plan-0.4.1.md) — complete, not committed

Suite green: Rust 179 tests (83 unit, 85 broker, 11 conformance; 2 measurement tests ignored), line coverage 96.5; Java 93.0; features 111/111.
Planned still: 088 (advisories job never run in CI, osv-scanner never run; `cargo deny` and licence-check pass locally), 089 (open point below), 091 (CLI reload postponed), 108 (actionlint never run). 106, 107, 109 are proven by workflow text/fake docker only (no CI run yet).
Also proven by hand: browser checks, example-run.sh, measure.sh, concurrency.sh, HEALTHCHECK `healthy` in a built image.

1 TLS rule: settings::tls_rule/TlsRule; cassandra LocalNodes host filter; provision::UNENCRYPTED_WARNING. 2 limits: throttle.rs, SecurityStore::attempt; transport::{Peer,FromPeer} (dep tower). 3 audit: store/security.rs, {postgres,kv}/security.rs, sql_common impl, migrations postgres/0007, mysql|sqlite/0004; remove_team/assign_service take &Actor; KV `audit` is in Cassandra `core`. 4-5 transport/certificate.rs, prepare_reloadable. 6 transport/hosts.rs, serve_with, settings allowed_hosts, apply() returns SettingChange. 8 app::typed_password (rpassword). 9 KvBackend::keys, KvStore::remove_orphans (ORPHAN_AGE 1 h), control::clean. 10 deny.toml, java/licence-allowed.txt, scripts/licence-check.sh, job `advisories`.

Decisions and deviations (batch 1):
- One `SecurityStore` trait instead of separate Limits/audit traits; sliding log of attempts; sign-in counted before verifying (parallel guesses), cleared on success.
- Audit also covers users, teams and tokens; shown to administrators only (names accounts and database); no REST route. CLI `config database set` enters it in the previous database, else the new one (5 s limit, warning printed).
- Orphan purge needs no start-up lock: SQL publications are transactions (only limit rows are purged); KV deletes only chunks older than 1 h.
- deny.toml: `unmaintained = "none"`; MPL-2.0 and BSL-1.0 allowed. aws-sdk-dynamodb without its legacy `rustls` feature (removed h2 0.3 / rustls 0.21 advisories; verify DynamoDB conformance in the suite).
- osv-scanner 2.7.1 and the `advisories` job never run (CI only); digest taken from the GitHub release API.
- CLI certificate reload postponed (plan).
- REQ-089 open point: the broker is in-process, but SystemOpener passes the URL with the set-up token to the browser opener as an argument, so other local users can see it while the opener/browser runs. A private redirect file was not used (sandboxed browsers may not read it). Needs the owner's decision.

Batch 2 map and decisions:
- 095 `Store::ping` (SQL `SELECT 1`; KV reads `meta/schema`, instead of the per-engine commands of the plan), `health.rs` route (5 s), `/health` open on plain remote and logged at debug.
- 096 `Command::Health`, `health::probe`: pins the leaf certificate of the file (not "trusted root": names cannot match loopback, CA-signed leaves cannot be roots). Renewed-not-reloaded file => unhealthy.
- 097 `provision::short_reason`, set-up routes only (settings page keeps the detail), new `GET /api/v1/setup/database/reason` (launch token), `control::UNUSABLE`, `#saved-reason` on setup.html (add to the browser check).
- 098 `ConfigPage.memory`. 099 `kv::PAGE` = 500 (DynamoDB `limit`, Cassandra `set_page_size`). 100 digests in Dockerfile and delivery.rs (change both). 101 broker/instances.rs.
- 102 `FixtureProject::against(jars, imports)`, jars in contract-analysis/target/boot4. 103 `app::logger`. 104 shade in plugin pom, `dependency-reduced-pom.xml` git-ignored (kept in module dir: moving it changes basedir); `META-INF/versions/**` dropped; JACKSON string split. 105 `TrustedCertificates` (client), `Settings.trust`, test uses the JDK keytool. 111 broker/transport.rs.
Batch 2 tests: 095 broker/health; 096 health.rs, broker/{health,delivery}; 097 provision.rs, broker/setup; 098 ui.rs; 099 store_conformance/engines; 100 broker/delivery; 101 broker/instances; 102 SpringBoot4AnalysisTest; 103 app.rs; 104 ShadedJarIT; 105 TrustedCertificatesTest, ConfigurationTest; 111 broker/transport.
Check at the first run: SpringBoot4AnalysisTest expectations, ShadedJarIT, a real Maven run of the shaded plugin (step 26 script), instances test.

Tests: 083 app.rs, broker/setup; 084 throttle, broker/security, conformance; 085 provision, kv/cassandra; 086 provision; 087 kv/tests, conformance; 088 broker/delivery; 089 broker/setup; 090 broker/{security,setup}, conformance; 091,092 transport/certificate, broker/security; 093 transport/hosts, broker/security; 094 throttle, broker/security, conformance.

Batch 3 (steps 23-29): scripts/{pull-images,example-run,measure,measures-doc,concurrency}.sh; tests/{measure,concurrency}.rs (ignored; share containers.rs by `#[path]`); AnalysisTimeTest (`-Dmeasure=true`); KvStore::retries; tests/browser (broker.sh memory broker, launcher.sh set-up broker with PATH emptied so no browser opens); store_conformance/tls.rs (child process + SSL_CERT_FILE; containers::start_with copies files, no bind mounts).
Tests: 106-110 broker/delivery (110 also tests/browser/pages.spec.js); 112 store_conformance/tls; 113 broker/delivery; 114 tests/measure, AnalysisTimeTest; 115 tests/concurrency.
Deviations (batch 3): Cassandra TLS uses `client_encryption_options` with the PEM factory (plan said server_encryption_options); example run uses SQLite, not memory (admin CLI cannot reach a memory store).
Gotchas: provision::open and `Command::Serve` are boxed (2 MiB test stacks overflowed); never rebuild MySqlConnectOptions from `to_url_lossy` (writes `ssl-ca=file: /path`); `awk` variable names `open`/`close` are reserved.
Debt: yanked sha2 and pin-project-lite versions in Cargo.lock (cargo deny warnings); DynamoDB Local under 50 writers has p95 about 4 s with 798 retries (shared meta record); architecture-quality.md does not link architecture-measures.md (Architect).

## 0.4.2
guava pinned to 33.7.2-android in `java/pom.xml` dependencyManagement (GHSA-xxph-c9ww-hj94). The CI `advisories` job scans the CycloneDX SBOM `java/target/bom.json` (`osv-scanner scan source -L`), not the pom files (sibling modules do not resolve). `tests/broker/delivery.rs` (REQ-088) asserts that exact command string: change both together.

## 0.5.0 (REQ-116..123: Camel 4, HttpClient 5, Retrofit, localhost HTTP and HTTPS; plan ai-docs/architecture-plan-0.5.0.md)

Details: docs/code-libraries.md (models, Camel rules, skip switches, HTTPS checks, tests).
Where registered: `Engine.library` (HttpClient5Model, RetrofitModel, CamelModel by owner; CamelModel also by Camel return type for inherited `from`/`rest`/`constant`); `ClientTypes` (library names for injection); `InterfaceClients.analyse` (Retrofit interfaces next to `@HttpExchange`); `Proxies.bind` (Retrofit `create` shares the map of `createClient`); `ClientAnalyzer.createsProxy` also true for `Retrofit.create`; `ClientAnalyzer.Result.rest()` -> `ProjectAnalyzer` (clients now analysed BEFORE endpoints) -> `EndpointExtractor.extract(service, version, rest)`; `Injection.componentProvider` (bean returning HttpComponent); `ApplicationConfig.resolvePlaceholders` (`{{key}}` only).
Gotchas: Camel 4.18 names the REST parameter class `ParamDefinition` (older `RestOperationParamDefinition`); a RouteBuilder helper must not be named like a `BuilderSupport` method (`body`, `simple` clash in fixtures); `ClassicRequestBuilder` lives in core5 (`io.support`); REST params are committed at `endParam` only; Retrofit 3 pulls OkHttp 4 (excluded in the pom); camel `${header.x}` after the host is a path variable, everything else in simple language is unresolved.
Deviations: test classpath has `camel-core-model` + `camel-http` 4.18.6 instead of the Spring Boot BOM and starter (examples use the starter); Camel/HttpClient 5 responses never recorded (ADR-143/144); example folders `camel-producer`, `camel-consumer` (ADR-149); `/release`-time measures of the 20% analysis-time target not taken.
REQ -> tests: 116 ConfigurationTest, CamelAnalysisTest; 117,118,119 CamelAnalysisTest; 120 HttpClient5AnalysisTest; 121 RetrofitAnalysisTest; 122 CamelExampleTest (+ CI job `example`, manual run with SQLite broker, plain and HTTPS); 123 TrustedCertificatesTest (2), broker/transport.rs `https_on_loopback_answers_to_localhost_and_the_ip_address_alike`.
Debt: Camel XML/YAML DSL, data formats and `BindingMode` not read; the default method of a Camel call without a header is GET (POST with a body step), a guess documented in the user docs; no `@GET`-style Retrofit `Observable` array wrapping; MySQL-in-Docker README steps not run (SQLite used).

## 0.6.0 (REQ-124..144; plan ai-docs/architecture-plan-0.6.0.md)

Details: docs/code-camel-xml.md, docs/code-pages.md.
Modules new: Rust `splash.rs` (+ `splash/changes.rs`, shared with build.rs by `#[path]`, std only), templates/splash.html, static/splash.js, build.rs writes OUT_DIR/splash_changes.rs; `Menu::splash_version/splash_changes` give the base template its data (no page struct changed). Java `clients/XmlRoutes` (SAX tree, link rules, rest, calls), `CamelModel.read(text, dynamic)` extracted from `emit` (shared), `ProjectClasses.directory()`, `AbstractContractMojo.requireSupportedProject` (camel-api major decides). Tests new: tests/{community_files,project_page,page_pictures}.rs, tests/browser/splash.spec.js, CamelStandaloneTest, CamelXmlTest, CamelXmlProviderTest; `FixtureProject.compile` creates resource sub-directories; `Reply.bytes` in tests/broker/support.rs and setup.rs.
Data files: github_page/{index.html,style.css,images,.nojekyll}; assets/images (originals kept); community files at root and `.github/`. Libraries table of the page is generated by hand from `cargo metadata` and the Java POMs: regenerate at each release (versions are checked against Cargo.lock and java/pom.xml by project_page.rs).
CSP: read pages `script-src 'self'; img-src 'self'`, script pages `img-src 'self'`; any test asserting a page has one script must count the splash script too (ui.rs 2, broker/web.rs 1 on read pages).
Gotchas: a new browser spec must set the splash as shown (pages.spec.js beforeEach) or the modal blocks clicks; `splash_changes` test reads the changelog, so a version bump needs its changelog entry before `cargo test`; the generated list is empty for the first version only; the Dockerfile/.dockerignore/delivery.rs lists were extended (assets/images/splash_screen.png, docs/changelog.md, releases).
Page before the first release says `No release exists yet`; project_page.rs then forbids release links, and after a release requires `/releases/download/v` links and `for release <version>` in the footer (remove the phrase and the test follows).
REQ -> tests: 017,130 ConfigurationTest; 124,125,126 community_files; 127 CamelStandaloneTest, ConfigurationTest; 128 CamelXmlTest; 129 CamelXmlProviderTest; 131,132,133 splash.rs, ui.rs, broker/web.rs; 134..143 project_page.rs; 144 page_pictures.rs.
Deviations: README links to the four community files added by the principal engineer (test needs them); XML route location = resource path as class name; Camel XML read only when the first 64 KiB of a file holds the Camel namespace (no warning for other XML files); Docker context checked with a throw-away COPY build, no full image build; the browser specs were written, not run (no Firefox run here).
Debt: page pictures quantised to 200 colours (a lossless variant is 450-960 KB); Cassandra conformance `concurrent replacements` test flaky under load (passed on rerun); splash list shows changelog bullets with REQ ids (user decision); the Libraries table is not generated by a script.

## 0.6.1 (REQ-015, 041, 043-045, 123, 138, 145-148; plan ai-docs/architecture-plan-0.6.1.md) — coded, suite below

- Modules: `transport.rs` (Mode::{Tls,Plain,Launcher}; `check_plain_address` = IPv4 127.0.0.1 only; `check_settings`; `NoPair`, `PlainAddress`, `Expired` errors; `admits_plain` closes non-loopback peers at accept; `plain_router(router, address, hosts)` = Host check only; REMOTE_API, `token_calls_only`, `ApiError::HttpsRequired` deleted), `transport/certificate.rs` (`check_start` refuses Expired), `transport/local_cert.rs` (`Spec` + `generate` = the one generator; `ensure` = launcher, unchanged parameters), `transport/issue.rs` (the `certificate` command, `IssueError`, `run`), `config.rs` (`Command::Certificate(CertificateArgs)`; `RuntimeSettings.transport` always "https"), `settings.rs` (`Context::use_default_pair`; `apply` checks plain address and `check_settings`), `app.rs` (`run_service`: default pair, plain address, pair, `check_start`; health uses the default pair too).
- Java: `BrokerAddress.parse` refuses plain http except host 127.0.0.1 (`PLAIN_HOST`), `isPlainLoopback`; mojo logs the loopback note once per session (`session.getUserProperties` key `contractbroker.plainNoted`); `allowInsecureHttp` is `Boolean`, a set value warns.
- Why the default pair is resolved in `Context::use_default_pair` and not in `resolve`: the launcher must keep its own `launcher.crt` and `config show` must not invent a pair.
- The old plain 0.4.0 setting is checked at `serve` and `apply`, not in `resolve`: `admin` and `config` still work with an old file.
- FINDING resolved (user decision, ADR-180): rustls/webpki refuses a CA as end entity, so the command makes `ca.crt`/`ca.key` (authority) and `broker.crt`/`broker.key` (leaf signed by it). `local_cert`: `generate_authority`, `generate_signed` (issuer rebuilt with `Issuer::new(authority_params, key)` from the fixed name and usages: no parsing, no rcgen `x509-parser` feature), `generate` (launcher, self-signed non-CA); `Spec.common_name` is a `String`. `issue::authority_usable` decides reuse on `--force` (key loads, CA, public key equals the key's, valid beyond the new end). `serve` never reads the authority. Tests use a real rustls verifier with `ca.crt` as the only anchor (wrong name and other authority refused). README uses `local-tls/` (gitignored) with explicit paths.
- Harnesses: plain listener tests stay on 127.0.0.1 (`Mode::Plain`, port 0); `support::tls_pair` for `app::run` serve tests; `tests/browser/broker.sh` makes a pair and starts HTTPS on port+2 and plain on the base port; `scripts/example-run.sh` likewise (manual).
- README Usage, `docs/usage-*.md` and `example/README.md` were edited by the engineer only as far as `tests/usage_steps.rs` needs (HTTPS steps, no openssl, one-line exception); the Documenter owns them.
- Flake seen once, not reproduced in 3 reruns: `accounts::the_initial_administrator_must_change_its_password_first` (log captured by a thread-local subscriber contained "password" under load); not related to 0.6.1.
- Disk: `target/` filled the disk once (56 GB debug); use `CARGO_INCREMENTAL=0` and delete `target/debug/incremental` and `target/llvm-cov-target` when space is short.
- REQ -> tests: REQ-015/145 `BrokerAddressTest`, `ConfigurationTest`; REQ-041 `delivery.rs` (image and no-pair tests); REQ-043 `transport.rs`; REQ-044/045 `transport.rs`, `teams.rs`, `transport.rs` unit tests; REQ-123/148 `usage_steps.rs`; REQ-138 `project_page.rs` (the page was edited now; the version link changes at release); REQ-146 `certificate.rs` (4 tests), `config.rs` unit, `TrustedCertificatesTest` (CA plus leaf); REQ-147 `transport.rs`, `settings/tests.rs`, `certificate.rs` unit, `delivery.rs`.
