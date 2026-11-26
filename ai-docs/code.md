# Code notes (AI)

## Index of human docs (managed)

- docs/code.md § Code — L1-4 (4 lines)
- docs/code.md § Sub-documents — L5-9 (5 lines)
- docs/code.md § Layout — L10-19 (10 lines)
- docs/code.md § Requirements to build and test — L20-25 (6 lines)
- docs/code.md § Commands — L26-39 (14 lines)
- docs/code.md § Conventions — L40-47 (8 lines)
- docs/code.md § Testing approach — L48-52 (5 lines)
- docs/code-broker.md § Code: broker — L1-4 (4 lines)
- docs/code-broker.md § Modules — L5-20 (16 lines)
- docs/code-broker.md § Running — L21-39 (19 lines)
- docs/code-broker.md § Administration — L40-52 (13 lines)
- docs/code-broker.md § REST API — L53-56 (4 lines)
- docs/code-broker.md § Main patterns — L57-63 (7 lines)
- docs/code-plugin.md § Code: Maven plugin — L1-4 (4 lines)
- docs/code-plugin.md § Modules — L5-14 (10 lines)
- docs/code-plugin.md § Using the plugin — L15-62 (48 lines)
- docs/code-plugin.md § What verify checks — L63-72 (10 lines)
- docs/code-plugin.md § How the analysis works — L73-81 (9 lines)
- docs/code-plugin.md § Limits of the analysis — L82-88 (7 lines)
- docs/code-plugin.md § Comparison rules — L89-91 (3 lines)

Refresh with `scripts/doc-index.sh docs/code*.md`.

## State (0.0.1)

All REQ-001..032 built and tested (status lines in docs/business*.md are the product side's to change). Suite green: Rust 30 tests, line coverage 98.2; Java 67 tests, 92.9. CI workflow unchanged (testcontainers works on the ubuntu runner).

## Module map

Rust `src/`: lib.rs, main.rs (wiring) | app (serve/run/shutdown) | config (clap: Cli, ServeArgs, AdminCommand) | model (name_type! macro) | store/mod (traits Store, AdminStore, records, Status, Check) | store/postgres (PgStore, PoolSettings, all SQL) | auth (generate, hash, authorize) | definitions (parse, check_openapi, check_clients) | resolve | api (router, handlers, read_json) | web (askama, CSP) | admin | error (ApiError). migrations/0001_init.sql (embedded; build.rs tracks it). templates/.
Tests `tests/broker/{main,support,store,api,web,admin}.rs`.

Java `java/`: contract-annotations (ContractProvider) | contract-core (Json, model records, check/{Report, ContractValidator, SchemaCompatibility, PathTemplate, References}, openapi/OpenApiReader) | contract-broker-client (BrokerClient, BrokerAddress, 2 exceptions) | contract-analysis (ProjectAnalyzer, ProjectClasses, Annotations, ApplicationConfig, TypeRef, SchemaBuilder, Mappings, EndpointExtractor; clients/{ClientAnalyzer, Engine, Interpreter, State, Value, Obj, Frame, Invocation, Observations, Injection, Provider, Proxies, InterfaceClients, UrlResolver, *Model}) | contract-maven-plugin (AbstractContractMojo, PublishMojo/VerifyMojo -> PublishRunner/VerifyRunner, Settings, Build, BranchDetector).

## Patterns and why

- Store traits with `impl Future + Send` (no async-trait); handlers generic over S.
- Body read by hand (`to_bytes`) after auth: refused writes never buffer 10 MiB; 413 = LengthLimitError.
- One active token per team: partial unique index `api_tokens_active` (REQ-030 "one write token per team").
- Clear token exists only in `auth::NewToken` (no Debug); `DatabaseUrl` Debug redacted; URL parse error replaced (would echo password).
- Analysis: own CFG worklist interpreter over immutable `Obj` snapshots in a per-state heap; merge differing values -> `Value::Unknown`; MAX_VISITS 40; helper depth 3 (`Engine.HELPER_DEPTH`).
- `Observations.select`: per call site prefer view with response, then depth 0; parametric failures of methods with callers are dropped unless nothing else remains.
- Constants never type a parameter (schema `{}`), to avoid false type breaks.
- External file precedence: `externalSwaggers` entry beats the broker file (`VerifyRunner.checkDeclaredFiles`, before any broker call; counterpartVersion "POM file"); unusable file = BROKEN_CONTRACT problem, mode applies, no fallback; finding text keeps the declared path only. `ExternalFile.read` is shared with publish.
- SchemaCompatibility: shared step budget 20000 (self-referring oneOf was exponential).

## Conventions

SPDX header on every .rs/.java (also build.rs). `// covers: REQ-NNN` above tests. No unsafe. Comments say why.

## Test strategy

Rust: one integration binary; `support::server()` shares one postgres:17-alpine container through `Weak` (removed when the last user drops; a static would never drop), one database per test. Java: `analysis.testing.FixtureProject` (in `contract-analysis/src/fixtures/java`, added as test source to analysis and plugin by build-helper 3.8.0; no test jar) compiles text fixtures with javax.tools; surefire `useManifestOnlyJar=false`. FakeBroker = JDK HttpServer. Shared wire fixture `java/contract-core/src/test/resources/client-definition.json` is included by `src/definitions.rs` tests (moving it breaks the Rust build of tests).

## Requirement -> tests

- 001,002: definitions.rs, tests/broker/{store,api}; ClientDefinitionJsonTest
- 003,005: tests/broker/store; 006: api; 007: web.rs, broker/web; 008: store, api
- 004: broker/api, BrokerClientTest, PublishMojoTest; 030,031: broker/{admin,api}, ConfigurationTest
- 009: broker/{store,api}, OpenApiReaderTest, BrokerClientTest, PublishMojoTest
- 010,011: PublishMojoTest, BrokerClientTest, EndpointExtractorTest
- 012,013,014: {RestTemplate,FluentClient,OtherLibraries}AnalysisTest, ClientDefinitionJsonTest
- 015,016,017: ConfigurationTest, PublishMojoTest, BrokerClientTest
- 018,019,023,024,026: VerifyMojoTest, ReportTest, BrokerClientTest
- 020,021,022: ContractValidatorTest, broker/api, VerifyMojoTest; 025: ContractValidatorTest
- 027: OtherLibrariesAnalysisTest (marker file), VerifyMojoTest; 028: analysis tests
- 029: QualityGateTest (5 modules, version = Cargo.toml, no module overrides jacoco); 032: model.rs, PublishMojoTest

## Known debt and limits

- No header-read timeout on the broker (axum::serve); request timeout only covers handlers: put a proxy in front.
- Lists not paginated; verification findings and runs never purged; no health route.
- External providers without a POM file: verify uses the broker file of this service AND version only (first build of a new version unchecked then).
- A POM file for a provider no call targets is not read by verify (publish still reads it).
- Analysis: no meta-annotations, no virtual dispatch through interfaces, client interfaces/controllers only from project classes, WebClient `BodyInserters` and OkHttp bodies untyped, `@ConfigurationProperties` lists/maps unread, Kotlin untested, `@ConfigurationProperties` on @Bean methods unsupported.
- Validator: request media types other than first/JSON ignored; enum values and nullability not compared; cookies ignored.
- Rust: `check_from_db`/`Status::from_db` fall back on unknown column text.
- Dependencies: no cargo-deny / Java vulnerability scan; testcontainers 0.27.3 (modules 0.15.0 pins it).

## Gotchas

- Local Java: JAVA_HOME = JDK 21 (default JDK 26-ea). `scripts/java-coverage.sh` runs `clean verify` (reactor resolves modules without install).
- swagger-compat-spec-parser excluded in contract-core (Swagger 1.x only).
- `scripts/pom-version.py`: every POM needs the parent version of our group.
- Axum routes must use the same param name per position (`{service}`).
- Docker tests pull postgres:17-alpine.
