# Code decisions per version (AI)

Decisions, deviations and proofs per version, kept for `grep`. General rules, gotchas and debt
live in `ai-docs/code.md`; requirement -> tests in `ai-docs/code-reqs.md`.

## 0.1.1 — Maven downloads in CI

- Run on ddfa9be, java job: BOM imports got HTTP 429 from Central. setup-java `cache: maven` keys on the POM hash, has no restore-keys, saves only on success.
- Now: `actions/cache` restore/save (SHA pinned) + `java/ci-settings.xml` (profile repo `google-maven-central` before central; not a `<mirror>`, so Central is the fallback) + `MAVEN_OPTS` retry count 5. 1.2.2 tag run: job `maven-central` had neither and got 429; it passes the file with `-gs` (never over `~/.m2/settings.xml`: setup-java credentials; merge checked with help:effective-settings).
- Verified with fake 429/404 servers on Maven 3.9.10 and 3.10.1: retry property is `aether.connector.http.*` (resolver 1.9) vs `aether.transport.http.*` (2.0), each ignores the other; defaults retry 429/503 3 times, 5 s linear; do not lower `intervalMax` (default 5 min bounds Retry-After).
- Test: `broker/delivery.rs::the_maven_mirror_and_retries_belong_to_the_ci_build_only` (no REQ).

## 0.2.0 — launcher, settings, map, MCP

- Modules: settings (+tests) | control | launcher (Opener trait; tests inject one) | map (pure) | mcp (rmcp 3, stateless) | transport/local_cert | store/{backend,map} + store/postgres/map | api/{map,setup}.
- `Backend` forwards every store trait (`forward!`), `NoDatabase` when empty; `require_database` guards /api/v1 and /mcp. Name/alias namespace: advisory lock + `ensure_service` (409 NameTaken). `run_with` future is not Send (dyn Read): tests use `join!`. Env is a map passed in (`Context`), never read inside.
- Database visibility (REQ-048): never hand `DatabaseStatus` to a template or JSON; use `DatabaseView` (`session::database_view`, or `DatabaseView::of(status, signed_in)` after a checked session). Anonymous JSON is exactly `{"database":{"connected":bool}}` (ADR-085).

## 0.3.0 — engines, outages, history

- Modules: model (Engine, DatabaseName, Severity) | settings/database | store/{engine (AnyStore), provision, history, mysql, sqlite, sql_common.rs (included by both), kv/{mod,store,memory,redis,dynamodb,cassandra}} | api/history. Migrations per dialect in migrations/{postgres,mysql,sqlite}. ContractProvider.severity -> analysis `clients/Provider` -> `Call.severity` (omitted when null).
- TLS for addresses (ADR-090): `DatabaseConfig::{Url, UnencryptedUrl}`; opt-out `--database-allow-unencrypted`. All rules in store/provision.rs (`postgres_url`, `mysql_url`, `check_redis_url`, DynamoDB interceptor `EncryptedOnly`). `PgStore::connect(url)` is test-only and applies no TLS rule.

## 0.4.0 — registration, teams, API page, listeners

- Owner = services.team_id (SQL) / Service.team then Name.team (KV). Set by `Store::register` and `AdminStore::assign_service` only; `remove_team` deletes the services. `auth::authorize` is only a fast refusal: the store re-checks inside the write (Unknown("token") 401, Unknown("service") 404, NotOwner 403). Writes never create services (`set_alias` without token excepted).
- SQL: `writing(tx, token)` locks team then token, then `lock_service`; register/remove also take the namespace lock after the team. Removal archives failed runs into `broken_archive`.
- KV: every dependent write is one `KvBackend::transact(Vec<Op>)` guarded by the versions of `meta/teams` and `meta/names`. `remove_team` = one transaction then `sweep` (each delete guarded by `while_removing`). New write paths must use `Changes`/`apply`, never `update` after a check.
- Cassandra: transactional collections share partition `core` (`is_core`, `place`); a conditional batch cannot cross partitions; core deletes are `IF EXISTS`; `adopt_layout` (called by provision::open) moves 0.3.0 records. DynamoDB: `TransactionCanceled` by condition/conflict -> false (retry).
- Broken-contract history = live runs + archive (`history::merge_runs`), cursor = run id.

## 0.4.1 — security hardening (REQ-083..115)

- One `SecurityStore` trait instead of separate limits/audit traits; sliding log of attempts; sign-in counted before verifying, cleared on success.
- Audit covers users, teams, tokens, settings; shown to administrators only; no REST route. CLI `config database set` enters it in the previous database, else the new one (5 s limit).
- Orphan purge needs no start-up lock: SQL publications are transactions; KV deletes only chunks older than 1 h (`ORPHAN_AGE`).
- deny.toml: `unmaintained = "none"`; MPL-2.0 and BSL-1.0 allowed. aws-sdk-dynamodb without its legacy `rustls` feature.
- REQ-089 open point (owner decision pending): `SystemOpener` passes the URL with the set-up token to the browser opener as an argument, visible to other local users while it runs.
- 095 `Store::ping` (SQL `SELECT 1`; KV reads `meta/schema`). 096 `health::probe` pins the leaf certificate of the file. 097 `provision::short_reason`, `GET /api/v1/setup/database/reason`. 099 `kv::PAGE` = 500. 100 digests in Dockerfile and delivery.rs (change both). 102 `FixtureProject::against(jars, imports)`. 104 shade in plugin pom, `dependency-reduced-pom.xml` git-ignored. 105 `TrustedCertificates`.
- Deviations: Cassandra TLS uses `client_encryption_options` with the PEM factory; example run uses SQLite, not memory (admin CLI cannot reach a memory store).

## 0.4.2

guava pinned to 33.7.2-android in `java/pom.xml` dependencyManagement (GHSA-xxph-c9ww-hj94). The CI `advisories` job scans the CycloneDX SBOM `java/target/bom.json` (`osv-scanner scan source -L`); `tests/broker/delivery.rs` (REQ-088) asserts that exact command string: change both together.

## 0.5.0 — Camel 4, HttpClient 5, Retrofit (REQ-116..123)

- Registration points: `Engine.library` (HttpClient5Model, RetrofitModel, CamelModel by owner; CamelModel also by Camel return type), `ClientTypes`, `InterfaceClients.analyse`, `Proxies.bind`, `ClientAnalyzer.createsProxy`, `ClientAnalyzer.Result.rest()` -> `ProjectAnalyzer` (clients analysed BEFORE endpoints) -> `EndpointExtractor.extract(service, version, rest)`, `Injection.componentProvider`, `ApplicationConfig.resolvePlaceholders` (`{{key}}` only). Human detail: docs/code-libraries.md.
- Deviations: test classpath has `camel-core-model` + `camel-http` 4.18.6 instead of the Spring Boot BOM and starter; Camel/HttpClient 5 responses never recorded (ADR-143/144); example folders `camel-producer`, `camel-consumer` (ADR-149).

## 0.6.0 — splash, page, standalone Camel, XML routes (REQ-124..144)

- Rust `splash.rs` (+ `splash/changes.rs`, shared with build.rs by `#[path]`, std only); `Menu::splash_version/splash_changes`. Java `clients/XmlRoutes`, `CamelModel.read(text, dynamic)`, `ProjectClasses.directory()`, `AbstractContractMojo.requireSupportedProject`.
- Deviations: README links to the four community files added by the engineer (test needs them); XML route location = resource path as class name; Camel XML read only when the first 64 KiB hold the Camel namespace; Docker context checked with a throw-away COPY build; browser specs written, not run here.

## 0.6.1 — HTTPS everywhere, the certificate command (REQ-145..148)

- `transport.rs`: Mode::{Tls,Plain,Launcher}; `check_plain_address` = IPv4 127.0.0.1 only; `admits_plain` closes non-loopback peers at accept; REMOTE_API, `token_calls_only`, `ApiError::HttpsRequired` deleted. `certificate.rs::check_start` refuses Expired. `issue.rs` = the `certificate` command. `Context::use_default_pair` (not in `resolve`: the launcher keeps `launcher.crt`, `config show` must not invent a pair). The old plain 0.4.0 setting is checked at `serve` and `apply`, not in `resolve`.
- ADR-180: rustls/webpki refuses a CA as end entity, so the command makes `ca.crt`/`ca.key` and `broker.crt`/`broker.key` (leaf signed by it). `generate_signed` rebuilds the issuer with `Issuer::new(authority_params, key)` (no parsing, no rcgen `x509-parser` feature). `issue::authority_usable` decides reuse on `--force`.
- Java: `BrokerAddress.parse` refuses plain http except host 127.0.0.1 (`PLAIN_HOST`); the loopback note is logged once per session (`contractbroker.plainNoted`); `allowInsecureHttp` is `Boolean`, a set value warns.
- README Usage, `docs/usage-*.md` and `example/README.md` were edited by the engineer only as far as `tests/usage_steps.rs` needs.

## 0.6.1 release consolidation

- Page: Security section without accepted risks, links `docs/usage-limitations.md` and `docs/architecture-security.md` (REQ-138); Libraries = 15 broker libraries (`BROKER_LIBRARIES` in tests/project_page.rs) + 6 shipped Java libraries (REQ-141).
- Tests faster: Cassandra test containers start with `JVM_EXTRA_OPTS=-Dcassandra.skip_wait_for_gossip_to_settle=0 -Dcassandra.ring_delay_ms=0` (`engines::CASSANDRA_ENV`, measured 60 s -> 6 s to CQL ready).

## 1.1.0 to 1.2.1 — moved from code.md at the 1.2.2 release

- 1.1.0 plan: batches 1-5 done (REQ-078, 088, 108, 167-171, 173-178, 180, 181); REQ-179 postponed (`ring` impossible without a fork: `scylla` 1.10.0 pulls `rustls`/`tokio-rustls` with aws-lc-rs defaults; SDK side tried and reverted: `aws-config` default-features=false + `credentials-process, rt-tokio, sso`, dynamodb `rt-tokio`, `aws-smithy-http-client` `rustls-ring` with `Builder::new().tls_provider(Provider::Rustls(CryptoMode::Ring)).build_https()`; the other way, all on aws-lc-rs, contradicts ADR-181/213). Batch 6 delivered: Java coverage from the `contract-coverage` `report-aggregate`; the two flaky tests: Cassandra conformance (longer write/CAS timeouts `engines::CASSANDRA_COMMAND`, one LWT at a time `CassandraBackend::turn`) and the first-password account test (one process subscriber, per-thread buffer `support::collect_log`, called by `admin.rs` before `init_logging`).
- 1.2.0 plan: all eight batches (REQ-182 to REQ-193). User decisions: `Right::ImportDefinitions` = writers and administrators, no team check (ADR-233 owning-team wording superseded); `prune_history` also deletes failed runs of live services older than `history_months` on every engine (over ADR-230). Swagger port: nested schema loses default/enum/discriminator/externalDocs by type and format (`swagger::kept`), converter notes not reproduced, Java fails on a sized-number default in a response schema; new fixture = write `NAME.swagger.*`, produce `NAME.openapi.json` with `OpenApiReader.read` (sorted keys) in a throwaway run.
- 1.2.1 gate times (8 cpus, 15 GB, load 6-8), s, before -> after: clippy 27; `cargo test` 277 -> dropped (ADR-239); `coverage.sh` 317 -> 219 (build 192 -> 148); `java-coverage.sh` 140 on JDK 21 -> 105 on JDK 26; total 763 -> ~353. Kept `[profile.dev] debug = "line-tables-only"` (215 -> 147 s), Maven `-T 1C` (128 -> 117 s). Rejected by measurement: merging small test binaries (built in parallel off the critical path), sharing containers (nothing to share), `llvm-cov --no-clean` (stale profraw). JDK 26 cause: Groovy of Gradle 8.11.1 ("Unsupported class file major version 70"); user decision: JDK 21 only when the default JDK is 24+.
- 1.2.2: serde/serde_core/serde_derive 1.0.229 yanked -> 1.0.230; page tests accept the previous release during a release window (`Releases::page_release`).

## 1.2.2 release consolidation

- Split (no behaviour change, verbatim moves): `store/sql_common.rs` 2117 -> 451 lines (helpers) + `sql_common/{shared,store,admin,account,map,history,security,retention}.rs` via `include!` (path resolves the same from mysql.rs or sql_common.rs); `store/kv/store.rs` 1899 -> 904 + child modules `store/{contracts,admin,account,interactions,history}.rs` (`use super::*`; `map` clashed with `crate::map`, hence `interactions`). Checked: `cargo check` of every engine feature alone and none with `-D warnings`, `store_conformance` (12 + 2 ignored, 53 s), `--lib store::` (21).
- `definitions::digest`: hex by table instead of 32 `format!` strings; test pins `sha256sum` of `{"a":1}`.
- Extra lints tried (`needless_pass_by_value`, `format_collect`, `or_fun_call`, `trivially_copy_pass_by_ref`): remaining hits are cold paths (config, connect), left.
