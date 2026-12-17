# Code index

Where each part of the code lives: area — module and main symbols — tests — requirements.
Rust paths are under `src/` and `tests/`; Java classes under
`java/<module>/src/main/java/name/andrealorenzani/contractbroker/`. The module graph and the
data flows are in [Code: module architecture](code-architecture.md).

## Broker (Rust)

| Area | Code | Tests | Requirements |
|---|---|---|---|
| Entry and commands | `main.rs:main` (wiring only), `app.rs:run`, `app.rs:run_with`, `app.rs:run_service`, `app.rs:bootstrap`, `config.rs:Cli`, `config.rs:Command` | `app.rs` unit, `config.rs` unit, `tests/broker/main.rs` | REQ-039, REQ-083, REQ-103 |
| Settings file and sources | `settings.rs:Context`, `settings.rs:Effective`, `settings.rs:resolve`, `settings.rs:Context::use_default_pair`, `settings/database.rs:DatabaseConfig` | `settings/tests.rs`, `tests/broker/setup.rs` | REQ-047, REQ-051, REQ-052, REQ-071, REQ-147 |
| Launcher (double-click start) | `launcher.rs:run`, `launcher.rs:Opener`, `transport/local_cert.rs:ensure` | `tests/broker/setup.rs` | REQ-046, REQ-089 |
| Set-up and settings changes | `control.rs:Control`, `control.rs:open_database`, `control.rs:clean`, `api/setup.rs:routes` | `tests/broker/setup.rs`, `tests/broker/outage.rs` | REQ-047 to REQ-050, REQ-090, REQ-097 |
| HTTPS, plain loopback, limits | `transport.rs:serve_with`, `transport.rs:prepare_reloadable`, `transport.rs:check_plain_address`, `transport.rs:plain_router`, `transport.rs:Limits`, `transport.rs:Mode` | `transport.rs` unit, `tests/broker/transport.rs` | REQ-043 to REQ-045, REQ-111, REQ-123, REQ-145, REQ-147 |
| Certificates | `transport/certificate.rs:Certificates` (reload, expiry), `transport/issue.rs:{run, write_set, renew, inspect}`, `transport/local_cert.rs:{generate_authority, reissue_authority, generate_signed, generate}`, `control.rs:write_certificates`, `api/certificates.rs:routes` | `certificate.rs`, `local_cert.rs` unit, `tests/broker/{certificate,config_page,security}.rs` | REQ-046, REQ-091, REQ-092, REQ-146, REQ-152, REQ-153, REQ-155 |
| Certificate chain, form fields and upload (2.1.0) | `transport/chain.rs:{assess, check_upload, certificate_blocks, issued_by}`, `transport/issue.rs:{write_set_with, renew_with, upload, checked_subject}`, `transport/local_cert.rs:Subject`, `api/certificates.rs:{make, upload}`, `transport.rs:plain_router` (upload refused), `templates/config_certificates.html`, `static/config.js` | `chain.rs` unit, `tests/broker/{certificate,security}.rs` | REQ-212, REQ-213, REQ-214 |
| Private key files | `transport/key_check.rs:check_private`, `transport/windows_acl.rs:{restrict, readable_by_others}` | unit tests of both (Windows ones in CI) | REQ-149, REQ-150 |
| Trusted proxies | `transport/proxies.rs:{parse_proxies, client_address}` | `proxies.rs` unit, `tests/broker/security.rs` | REQ-156 |
| Host names | `transport/hosts.rs:HostNames`, `parse_host_names`, `transport.rs:check_host` | `hosts.rs` unit, `tests/broker/{security,transport}.rs` | REQ-093, REQ-175 |
| Health | `health.rs:route` (`/health`), `health.rs:probe` (the `health` command) | `health.rs` unit, `tests/broker/health.rs` | REQ-095, REQ-096 |
| Router and REST API | `api.rs:router`, `api.rs:publish`, `api.rs:read_body`, `api.rs:require_database`, `api/{teams,endpoints,history,map}.rs:routes` | `tests/broker/api.rs`, `teams.rs`, `map.rs`, `outage.rs` | REQ-001 to REQ-009, REQ-026, REQ-053 to REQ-059, REQ-065 to REQ-070, REQ-073, REQ-076, REQ-077 |
| Documents | `definitions.rs:{parse, check_openapi, check_clients, digest, api_version}`, `migrations/*/*_digests.sql`, `store/security.rs:AuditEvent::version_changed` | `definitions.rs` unit, `tests/broker/{store,api}.rs`, `store_conformance/behaviour.rs`, `map.rs` unit | REQ-001, REQ-002, REQ-068, REQ-157 to REQ-160 |
| Resolve and consumers | `resolve.rs:endpoints`, `resolve.rs:consumers` | `tests/broker/api.rs` | REQ-020 to REQ-022 |
| Map and impact | `map.rs:build`, `map.rs:affected`, `map.rs:summarize`, `store/map.rs:MapStore` | `map.rs` unit, `tests/broker/map.rs` | REQ-054 to REQ-059, REQ-065 to REQ-067 |
| Tokens and teams | `auth.rs:authorize`, `auth.rs:registrant`, `auth.rs:hash`, `api/teams.rs:register` | `tests/broker/teams.rs`, `admin.rs` | REQ-004, REQ-030, REQ-031, REQ-072, REQ-073, REQ-081, REQ-082 |
| Accounts and sessions | `account.rs:Passwords`, `account.rs:check_password`, `session.rs:authenticate`, `session.rs:Session::require`, `session.rs:csrf_token`, `rights.rs:allows`, `api/account.rs:routes` | `account.rs`, `session.rs`, `rights.rs` unit, `tests/broker/accounts.rs` | REQ-033 to REQ-040 |
| Sign-in and registration limits, audit | `throttle.rs:Throttle`, `store/security.rs:SecurityStore`, `control.rs:audit` | `throttle.rs` unit, `tests/broker/security.rs`, `store_conformance/behaviour.rs` | REQ-084, REQ-090, REQ-094 |
| Administration CLI | `admin.rs:execute`, `admin.rs:configure`, `config.rs:AdminCommand` | `admin.rs` unit, `tests/broker/admin.rs` | REQ-030, REQ-031, REQ-034, REQ-050 |
| Web pages | `web.rs:{routes, Menu, Area, require, security_headers}`, `ui.rs:{AREAS, SCRIPTS}` (login, account, configuration areas, set-up, map, API, reference), `templates/`, `static/{app,account,config,map,api,reference,service}.js`, `static/style.css` | `web.rs`, `ui.rs` unit, `tests/broker/{web,teams,config_page}.rs`, `tests/browser/` | REQ-007, REQ-039, REQ-040, REQ-078, REQ-171 |
| Team tree, API table, endpoint list (2.1.0) | `navigation.rs:{apis, calls_into, changes, tree, rows, matches}`, `web/navigation.rs:{teams_page, api_rows, endpoints_page, team_redirect}`, `ui.rs:api`, `templates/{teams,api,api_endpoints}.html`, `static/api.js` (import button) | `navigation.rs` unit, `tests/broker/{navigation,teams}.rs` | REQ-215, REQ-216, REQ-217 |
| API reference | `ui.rs:reference`, `templates/reference.html`, `static/reference.js:{drawReference, schemaRow, example}` | `ui.rs` unit, `tests/broker/web.rs`, `tests/browser/service.spec.js` | REQ-167, REQ-187 |
| Service page | `web/service.rs:{service_page, runs_page, load, check, call_rows}`, `templates/{service,service_runs,run_rows}.html`, `static/service.js` | `web/service.rs` unit, `tests/broker/{web,service_page}.rs`, `tests/browser/service.spec.js` | REQ-168, REQ-169, REQ-183 to REQ-186 |
| Test badge | `verification.rs:{pairs, latest_per_consumer, badge}` | `verification.rs` unit, `tests/broker/service_page.rs`, `store_conformance/behaviour.rs:retention` | REQ-182 |
| Retention | `retention.rs:{check, pass, spawn}`, `store/retention.rs:RetentionStore`, `api/admin.rs`, `templates/config_retention.html` | `retention.rs` unit, `tests/broker/paging.rs`, `store_conformance/behaviour.rs:retention` | REQ-189, REQ-190 |
| Paged lists | `api/paging.rs:{PageQuery, Page, answer}` | `api/paging.rs` unit, `tests/broker/paging.rs` | REQ-191, REQ-192 |
| Browser import | `api/import.rs`, `document.rs:parse`, `swagger.rs:convert`, `static/api.js` | `document.rs`, `swagger.rs` unit, `tests/swagger2.rs`, `tests/broker/import.rs`, `tests/browser/service.spec.js` | REQ-193 |
| Fault details | `model.rs:FaultDetails`, `api/map.rs:{FaultInput, fault_body, write_fault}`, `migrations/*/*_fault_details.sql` | `model.rs` unit, `tests/broker/{map,setup}.rs`, `store_conformance/behaviour.rs:faults_and_outages` | REQ-169, REQ-170 |
| Splash screen | `splash.rs:changes`, `splash/changes.rs` (shared with `build.rs`), `static/splash.js` | `splash.rs`, `ui.rs` unit, `tests/broker/web.rs` | REQ-131 to REQ-133 |
| MCP | `mcp.rs:service`, `mcp.rs:Tools` (with `declare_outage`, shared with `api/map.rs:declare_outage`), `mcp.rs:check_origin` | `tests/broker/map.rs` | REQ-058, REQ-166 |
| Errors | `error.rs:ApiError` | every API test | — |
| Names and roles | `model.rs:Username`, `Role`, `Engine`, `DatabaseName`, `Severity`, `name_type!` | `model.rs` unit | REQ-032, REQ-033, REQ-035, REQ-062, REQ-067 |

## Storage (Rust)

| Area | Code | Tests | Requirements |
|---|---|---|---|
| Store traits | `store/mod.rs:Store`, `AdminStore`, `Broker`, `store/accounts.rs:AccountStore`, `store/history.rs:HistoryStore` | `tests/store_conformance/behaviour.rs` | REQ-003, REQ-005, REQ-062, REQ-069, REQ-070 |
| Engine choice and opening | `store/provision.rs:open`, `provision.rs:test`, `provision.rs:short_reason`, `store/engine.rs:AnyStore`, `store/backend.rs:Backend` | `provision.rs` unit, `store_conformance/engines.rs`, `tls.rs` | REQ-062, REQ-071, REQ-085, REQ-086, REQ-097, REQ-112, REQ-174 |
| PostgreSQL | `store/postgres/{mod,accounts,history,map,security}.rs:PgStore`, `migrations/postgres/` | `tests/broker/*` (all on PostgreSQL) | REQ-062 |
| MySQL and SQLite | `store/mysql.rs:MySqlStore`, `store/sqlite.rs:SqliteStore`, `store/sql_common.rs` (included by both: shared helpers; one file per trait in `store/sql_common/{shared,store,admin,account,map,history,security,retention}.rs`), `migrations/{mysql,sqlite}/` | `store_conformance/engines.rs`, `migration.rs` | REQ-062, REQ-072 |
| Key-value engines | `store/kv/store.rs:KvStore` (records and shared methods; one trait per file in `store/kv/store/{contracts,admin,account,interactions,history}.rs`), `store/kv/mod.rs:KvBackend`, `kv/retention.rs`, `kv/{memory,redis,dynamodb,cassandra}.rs`, `kv/security.rs:remove_orphans` | `kv/tests.rs`, `store_conformance/{engines,transactions}.rs` | REQ-062, REQ-081, REQ-087, REQ-099 |

## Maven and Gradle plugins (Java)

| Area | Code | Tests | Requirements |
|---|---|---|---|
| Goals and tasks | `maven/AbstractContractMojo`, `PublishMojo`, `VerifyMojo`, `gradle/ContractBrokerPlugin`, `ContractBrokerExtension`, `ContractBrokerTask`, `PublishTask`, `VerifyTask` | `ConfigurationTest`, `PublishMojoTest`, `VerifyMojoTest`, `ShadedJarIT`, `GradleBuildIT` | REQ-017, REQ-024, REQ-030, REQ-104, REQ-116, REQ-127, REQ-130, REQ-164 |
| Publish and verify | `runner/Settings`, `PublishRunner`, `VerifyRunner`, `Build`, `BranchDetector`, `ExternalFile`, `SupportedProject` | `PublishMojoTest`, `VerifyMojoTest`, `BranchDetectorTest`, `SupportedProjectTest` | REQ-004, REQ-009 to REQ-011, REQ-015, REQ-016, REQ-018 to REQ-027, REQ-053, REQ-054, REQ-068, REQ-072, REQ-162 |
| Broker client | `client/BrokerClient`, `client/BrokerAddress`, `client/TrustedCertificates` | `BrokerClientTest`, `BrokerAddressTest`, `TrustedCertificatesTest` | REQ-015, REQ-045, REQ-105, REQ-123, REQ-145, REQ-146, REQ-154 |
| Contracts and checks | `core/check/ContractValidator`, `SchemaCompatibility`, `Report`, `core/openapi/OpenApiReader`, `core/model/*` | `ContractValidatorTest`, `ReportTest`, `OpenApiReaderTest`, `ClientDefinitionJsonTest`, `QualityGateTest` | REQ-002, REQ-009, REQ-020, REQ-021, REQ-024 to REQ-026, REQ-029 |
| Endpoint analysis | `analysis/ProjectAnalyzer`, `EndpointExtractor`, `SchemaBuilder`, `ApplicationConfig`, `Kotlin` | `EndpointExtractorTest`, `ServiceNameAnalysisTest`, `SpringBoot4AnalysisTest`, `KotlinAnalysisTest` | REQ-011, REQ-053, REQ-102, REQ-165 |
| Client analysis | `analysis/clients/ClientAnalyzer`, `Engine`, `Interpreter`, `Observations`, `Injection`, `Proxies`, `InterfaceClients`, the `*Model` classes | `RestTemplateAnalysisTest`, `FluentClientAnalysisTest`, `OtherLibrariesAnalysisTest`, `HttpClient5AnalysisTest`, `RetrofitAnalysisTest`, `SeverityAnalysisTest` | REQ-012 to REQ-014, REQ-027, REQ-028, REQ-067, REQ-068, REQ-120, REQ-121 |
| Response bodies parsed by the code | `analysis/clients/ResponseModel`, `Engine.parsed`, `Engine.accept` | `ResponseTypeAnalysisTest`, `VerifyResponseFieldTest` | REQ-181 |
| Camel | `analysis/clients/CamelModel`, `XmlRoutes`, `YamlRoutes` | `CamelAnalysisTest`, `CamelStandaloneTest`, `CamelXmlTest`, `CamelXmlProviderTest`, `CamelExampleTest`, `CamelYamlTest`, `Camel3AnalysisTest` | REQ-116 to REQ-119, REQ-122, REQ-127 to REQ-129, REQ-161 to REQ-163 |
| Annotations | `ContractProvider`, `ContractServiceName` (package root of `contract-annotations`) | analysis tests | REQ-053, REQ-067 |
| Contract rules, EXPECTED data and WARN for a provider with no definition (2.1.0) | `core/check/{Check.PROVIDER_NOT_DEFINED, ExpectedFields, SchemaCompatibility}`, `runner/VerifyRunner:{checkProviders, checkPromises}`, `analysis/SchemaBuilder:{isRequiredConstraint, isExpected}`, `annotations/ContractExpected`, `store/mod.rs:Check::ProviderNotDefined` | `ExpectedFieldsTest`, `ContractValidatorTest`, `ExpectedDataTest`, `VerifyMojoTest`, `tests/broker/api.rs` | REQ-207 to REQ-210 |
| Analysis time | — | `AnalysisTimeTest` (`-Dmeasure=true`), `tests/measure.rs`, `tests/concurrency.rs` (ignored, run by scripts) | REQ-114, REQ-115 |
| External providers of a build | `runner/{VerifyRunner, ExternalFolder, ExternalFile}.java` | `VerifyMojoTest`, `GradleBuildIT` | REQ-188 |

## Flutter apps (Dart and Java)

| Area | Code | Tests | Requirements |
|---|---|---|---|
| Annotation | `dart/contract_broker_annotations/lib/contract_broker_annotations.dart:ContractProvider` | `annotation_test.dart` | REQ-196, REQ-201 |
| Command line, project and settings | `dart/contract_broker_flutter/lib/src/{cli,project,config,branch,publish,verify,broker}.dart` | `command_test.dart`, `settings_test.dart` | REQ-197, REQ-198, REQ-200, REQ-201 |
| Reading the Dart code | `lib/src/scan/{scanner,calls,url,schemas,response}.dart:scanProject` | `analysis_test.dart` | REQ-196, REQ-199 |
| Comparison rules | `lib/src/check/validator.dart:validateCall`, `check/schema_compatibility.dart` | `comparison_test.dart`, `SharedMobileFixturesTest`, `VerifyMojoTest` | REQ-199 |
| Apps in the broker | no code of its own: a service with clients only | `tests/broker/mobile.rs` | REQ-198, REQ-199, REQ-205 |
| Gradle plugin of the Android build | `java/contract-flutter-gradle-plugin`: `ContractBrokerFlutterPlugin`, `FlutterContractTask`, `FlutterApp` | `FlutterPluginTest` | REQ-197 |
| Publication to pub.dev and Maven Central | `.github/workflows/build.yml` (jobs `dart`, `pub-dev`, `maven-central`) | `tests/broker/delivery.rs` | REQ-202 |
| Example app | `example/flutter-app/` | `contract_test.dart` | REQ-206 (in part) |
| README picture, Maven Central wording | `README.md`, `assets/images/splash_readme.png`, `github_page/index.html` | `tests/usage_steps.rs` | REQ-203, REQ-204 |

## Delivery and project files

| Area | Code | Tests | Requirements |
|---|---|---|---|
| Container, CI, supply chain | `Dockerfile`, `.dockerignore`, `.github/workflows/build.yml`, `deny.toml`, `tests/fixtures/yanked/`, `java/ci-settings.xml`, `example/`, `scripts/example-run.sh` | `tests/broker/delivery.rs`, `tests/broker/instances.rs` | REQ-041, REQ-042, REQ-060, REQ-061, REQ-080, REQ-088, REQ-100, REQ-101, REQ-106 to REQ-110, REQ-113, REQ-173, REQ-176 |
| Local stack (2.1.0): MySQL certificate from the broker's authority, `ssl-ca` in the database URL | `deploy/local-stack/{compose.yaml, .env.example}`, `store/provision.rs:mysql_url` | `tests/broker/delivery.rs`, `provision.rs:an_address_of_another_machine_requires_verified_tls` | REQ-220 |
| Plugins off by default (2.1.0) | `maven/AbstractContractMojo.skip`, `gradle/ContractBrokerExtension.skip`, `gradle/flutter/ContractBrokerFlutterExtension.skip`, `example/*/pom.xml` | `ConfigurationTest`, `GradleBuildIT`, `FlutterPluginTest`, `tests/broker/delivery.rs` | REQ-218 |
| Test suite and its JDKs | `scripts/coverage.sh`, `scripts/java-coverage.sh` (`jdk21`), `[profile.dev]` in `Cargo.toml`, the surefire executions of `java/contract-gradle-plugin/pom.xml` | `tests/broker/delivery.rs`, `GradleBuildIT` | REQ-194, REQ-195 |
| Project page | `github_page/index.html`, `github_page/style.css`, `github_page/images/` | `tests/project_page.rs`, `tests/page_pictures.rs` | REQ-134 to REQ-144 |
| Community files and usage steps | `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `README.md`, `docs/usage-*.md` | `tests/community_files.rs`, `tests/usage_steps.rs` | REQ-123 to REQ-126, REQ-148 |
