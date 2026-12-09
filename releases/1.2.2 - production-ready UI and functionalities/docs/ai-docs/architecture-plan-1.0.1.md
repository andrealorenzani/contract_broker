# Technical plan 1.0.1 (architect, PLAN; owner: architect)

Scope: the business scope of 1.0.1 in `docs/business.md` (§ Scope of 1.0.1). Order requested by the owner: certificates and sign-in first (batches 1 and 2), then analysis (batches 3 to 6), then documents and packaging (batch 7). Decisions: ADR-182 to ADR-201 in `ai-docs/architecture-adr.md`. Human docs: `docs/architecture-certificate.md`, `docs/architecture-hardening.md`, `docs/architecture-versions.md`, `docs/architecture-build-tools.md`, `docs/architecture-camel.md`, `docs/architecture-map.md`, `docs/architecture-plugin.md`, `docs/architecture-transport.md`.

Facts checked in the code at 0.6.1 (the starting point):
- Loopback plain HTTP is already off by default: `ServeArgs.http_listen` is `None` unless `--http-listen` or `CONTRACTBROKER_HTTP_LISTEN` is set (`src/config.rs`, doc comment "off by default").
- The certificate reload exists: `transport::certificate::Certificates::reload()` keeps the old pair on failure (`src/transport/certificate.rs`); no route calls it yet.
- The key-file rule is `check_private` in `src/transport.rs`: Unix refuses `mode & 0o077 != 0`; non-Unix is a no-op.
- The launch (set-up) token is generated in-process by `launcher::run` (`src/launcher.rs`, `cbl_` prefix, 32 random bytes) and passed to the browser in the URL fragment; the opener receives the full URL as a command argument (visible in the process list of other local users).
- Sign-in lock: `store.attempt(key, rule, now)` on a generic tally (`src/store/security.rs`, all engines); the account key is per account; the registration limit (REQ-094) uses the same tally with a per-address key.
- Authority renewal today: `--force` reuses `tls/ca.crt` and `tls/ca.key` only while valid for longer than the new server certificate, else makes a new authority (ADR-180).
- `service_versions` stores `endpoints` and `clients` as JSON (PostgreSQL `jsonb`); `publications` has one row per publish; `deployments` and `verification_runs` are keyed by service and version.
- Plugin: `caCertificate` is one `String` (`AbstractContractMojo`, property `contractbroker.caCertificate`).
- Camel: `camel-core-model` 4.18.6 and `camel-http` in `contract-analysis`; the Camel detectors are the 0.5.0 and 0.6.0 ones; no Camel 3 and no YAML.
- MCP (`src/mcp.rs`): tools `services`, `faults` (read), `mark faulty`, `clear faulty` (team token in `Authorization`); no outage tool.
- Migrations: `migrations/postgres` 0001 to 0007, `migrations/mysql` 0001 to 0004, `migrations/sqlite` 0001 to 0004.
- Libraries checked on Maven Central and crates.io at PLAN: Camel 3 latest `3.22.4` (`camel-core`, `camel-http`), `camel-ahc` 3.x and 4.x; Gradle API and TestKit `dev.gradleplugins` latest `8.11.1`; `kotlinx-metadata-jvm` latest `0.9.0`; ASM `9.11.1` (in use); `windows-sys` `0.101.0` (MIT OR Apache-2.0, MSRV 1.85). Versions to re-check at build.

## Batch 1 — certificates (REQ-089, REQ-091, REQ-149, REQ-150, REQ-152, REQ-153, REQ-154, rewritten REQ-044, 045, 123, 138, 145, 148)

Steps:
1. Key-file check: move `check_private` from `src/transport.rs` to `src/transport/key_check.rs`. Unix host: unchanged rule. Container (ADR-185): when `/.dockerenv` or `/run/.containerenv` exists and the owner uid of the file is not the process uid, the mode bits are not decisive: warn, do not refuse (the operator keeps the key owner-only on the host). Detection through an injected `fn(&Path) -> bool` so tests run on Linux. Test: REQ-149.
2. Windows key rule: `src/transport/windows_acl.rs` (`#[cfg(windows)]`, `windows-sys`): `write_owner_only(path)` sets a protected DACL with one read ACE for the current user SID; `check_owner_only(path)` refuses an ACE granting read to any principal other than the current user, SYSTEM and the built-in Administrators group (ADR-186). Used by `transport::local_cert` for both keys (created new) and by `check_private`. Tests: `#[cfg(windows)]`, run on a Windows CI job (step in `build.yml`). Test: REQ-150.
3. Authority renewal (ADR-183): `transport::local_cert::renew_authority(folder)` reads `tls/ca.crt` (name, validity) and `tls/ca.key` (same key pair, `rcgen::KeyPair::from_pem`); refuses with a message when `ca.key` is missing (the clients must then get a new authority by the command with `--force` and a new trust file). Re-issues `ca.crt` with the same subject, same public key, new not-after (3650 days); re-issues the server pair signed by it (new server key). Report: clients must replace `ca.crt`. Command `certificate --force` uses it when the authority is expired or about to expire. Test: REQ-153 (same SPKI, same subject, new validity, server issuer equals new CA, refusal without `ca.key`).
4. Certificate API (ADR-182): new `src/api/certificates.rs` under `/api/v1/admin/certificates`: `GET` (status: names, days left of each file, `ca.crt` present, key present, no key content), `POST` (make the set when no `ca.crt` exists; answer 409 when it exists; renewal is a separate call), `POST /renew` (REQ-153), `GET /authority` (`ca.crt` download only; `ca.key` has no route), `POST /reload` (ADR-184). Admin session, CSRF and Origin checks as the other admin routes. Audit (REQ-090): each make, renew and reload is recorded with the outcome. Test: REQ-152 and REQ-091 (non-admin 403; no key in any response; 409 without change; days left shown).
5. Reload (REQ-091): `POST /reload` calls `Certificates::reload()`; the failure reason goes back in the answer; the current pair stays in use. No command-line subcommand (REQ-050 exception). Test: a new pair written to the configured paths is served after reload; an invalid pair keeps the old one and returns the reason.
6. Set-up token (REQ-089, ADR-187): owner decision (option B): the launcher writes `setup-open.html` (mode `0600` on Unix) in the settings folder; it holds the broker URL with the token in the fragment and redirects to the broker; the opener receives only the file path, never the token. Test: the opener argument list contains no `cbl_` value; the file is mode `0600` on Unix and removed when the broker stops.
7. Plugin lists (REQ-154, ADR-191): `caCertificate` becomes a comma-separated list of paths (trimmed, blanks ignored); `AbstractContractMojo` loads every file into one `KeyStore` trust store; without the setting, the JDK store as today. Gradle plugin uses the same rule (batch 5). Java tests: two files trusted; one missing file names its path and stops; blank entries ignored.
8. Loopback (ADR-190, rewritten REQ-044, 045, 123, 138, 145, 148): no behaviour change. Tests: default `ServeArgs` and settings have no plain listener; a plain listener on a non-loopback address is refused (existing test kept); a Rust test reads `README.md` and `docs/business-usage.md` and checks that the HTTPS start steps of REQ-148 appear in order (assumption, as REQ-124 to REQ-126). Rewrite the README local-exception line.

Tests per REQ (batch 1): REQ-149 key check with container and host cases; REQ-150 Windows (cfg); REQ-152 form and downloads; REQ-153 renewal; REQ-154 Java; REQ-091 reload; REQ-089 opener and file; REQ-044/045/123/145/148 default-off and README test.

## Batch 2 — sign-in (REQ-155, REQ-156)

Steps:
1. Account rule (REQ-155, ADR-188): in the sign-in handler, an account whose role is administrator skips the per-account tally (never locked by the account rule). Other accounts keep REQ-084 (5 failed sign-ins in 10 minutes, 15 minutes).
2. Address rule (REQ-155): every sign-in attempt counts on key `signin-address:<client address>` with the REQ-084 rule applied per address (5 failed in 10 minutes, then 15 minutes refused); a locked address is refused for every account, administrators included. Same `store.attempt`, no migration.
3. Trusted proxies (REQ-156, ADR-189): settings key `trusted_proxies` (list of IP addresses, default empty) in `settings.toml`; page field in the configuration page; effective at the next start (REQ-051 rule). `client_address(peer, headers, trusted)`: when the peer is trusted, the rightmost `X-Forwarded-For` entry that is not trusted; otherwise the peer. Used by registration (REQ-094) and by the address rule of step 2.
4. Tests: an administrator is never locked by the account rule, but 5 failed attempts from one address refuse that address for everyone; a non-admin account is locked after 5 failures; in every engine by the shared conformance tests (`src/store/kv/tests.rs` and the SQL conformance module); `X-Forwarded-For` honoured only from a trusted peer; empty list ignores the header; registrations from 11 forwarded addresses through a trusted proxy all succeed; an untrusted peer's header is ignored.

Risk (business accepted): behind a proxy that is not in the list, all clients share one address; 5 failed sign-ins from any of them lock that address for 15 minutes. The page states this next to the list.

## Batch 3 — versions (REQ-157 to REQ-160)

Steps:
1. `definitions::api_version(path: &str) -> Option<&str>` (ADR-192): the first path segment that is `v` followed by one or more digits (`/v2/orders`, `/api/v1/orders`); none means unversioned. Pure function, unit tests (`/v2`, `/v2/`, `/api/v1/x`, `/v2x/a` no, `/v/a` no, `/v1/v2/a` gives `v1`, `/V1/a` no, `/v01/a` gives `v01`).
2. Read side (REQ-157, REQ-158): the endpoint listing, the API page, the map calls and the client definitions carry `apiVersion` (absent = unversioned, shown as "unversioned" in the page); the API page filter `apiVersion` (distinct from the service-version filter `version` of REQ-077) combines with the other filters. No stored column.
3. Republication (REQ-159, ADR-193): `Store::publish` computes the SHA-256 of the canonical JSON (keys sorted recursively, compact) of the new document; compares with `service_versions.endpoints_sha256` or `clients_sha256` (new columns). Equal: no write at all (no `publications` row, no history event). Different: replace, write `publications`, write history event `version_changed` (kind added to `src/store/history.rs`). Null digest (before 1.0.1): the stored document is read and digested once, then compared. Same rule for `external_swaggers` through a digest column in the same table layout (TECHNICAL, one rule).
   Migrations: PostgreSQL `0008_digests.sql`, MySQL `0005_digests.sql`, SQLite `0005_digests.sql`: `ALTER TABLE service_versions ADD COLUMN endpoints_sha256 CHAR(64) NULL` and one more statement for `clients_sha256` (SQLite needs one `ADD COLUMN` per statement). Key-value engines: one optional field in the version record (no migration, absent = null).
4. Deployments and verification (REQ-160): no code change expected (publish does not touch `deployments` or `verification_runs`); a test publishes, deploys, republishes with a changed definition, and checks the deployment row is kept and the next verification run compares the new definition.
5. Tests per REQ: REQ-157 unit and endpoint tests; REQ-158 API filter and map field; REQ-159 same definition gives no new `publications` row and no history; changed gives both; one shared conformance test over PostgreSQL, MySQL, SQLite (testcontainers, as ADR-004), memory, Redis, DynamoDB Local, Cassandra; REQ-160 as step 4.

## Batch 4 — Camel (REQ-161, REQ-162, REQ-163)

Steps (Java, `java/contract-analysis`):
1. YAML routes (REQ-161, ADR-194): detector for `*.yml` and `*.yaml` under the main sources and resources whose root is a sequence with a `route`, `rest` or `from` entry. Read with Jackson YAML into a tree (`JsonNode`), never bound to classes; files over 1 MiB are skipped with a finding. Records `to`, `toD` (readable URI) and `rest` verbs as REQ-128 records them. Provider rule of REQ-129 applies to the class that loads the file.
2. Camel version (REQ-162, ADR-195): read `META-INF/maven/org.apache.camel/camel-api/pom.properties` (or the jar name) on the compile classpath; major 3 or 4. Camel 3 with Spring Boot (`spring-boot` on the classpath and any Camel 3 Spring Boot artefact) stops the build with a clear message. Camel 3 standalone runs the existing detectors (Java DSL, XML, YAML). The fixtures use Camel 3.22.4 jars at test scope.
3. camel-ahc (REQ-163, ADR-196): the producer endpoints `ahc:` and `ahc:http(s)://` in `to`, `toD` and `ProducerTemplate` calls, recorded with library `camel-ahc`; the response limit of REQ-117 applies. The `schemaVersion` of the client definition stays 1 (a new string value only).
4. Tests: a Spring Boot fixture and a standalone fixture with YAML routes (`to`, `toD`, `rest`), provider from `@ContractProvider` on the loading class; a Camel 3 standalone fixture in Java DSL, XML and YAML, same publish and verify results as the Camel 4 fixture; a Camel 3 with Spring Boot fixture refused with the message; a `camel-ahc` fixture recorded. The 500-class measurement of `docs/architecture-measures.md` is repeated: the YAML and version reads add at most 10 % (assumption).

## Batch 5 — Gradle and Kotlin (REQ-164, REQ-165)

Steps:
1. Module `java/contract-runner` (ADR-198): the publish and verify flows, the broker-URL rule, the configuration checks and the Spring Boot and Camel project checks move out of `contract-maven-plugin` into this module, with plain inputs (class directories, classpath files, settings). The Maven plugin keeps only the Maven wiring. Behaviour and tests of the Maven plugin stay the same (existing tests are the regression).
2. Module `java/contract-gradle-plugin` (ADR-197): plugin id `name.andrealorenzani.contractbroker`; extension `contractBroker` (broker URL, service name, environment, check modes, external Swagger files, branch, publication switch, `caCertificate`), with `Property` types so Groovy and Kotlin DSL both work; tasks `contractBrokerPublish` and `contractBrokerVerify` (ADR-199): inputs `@InputFiles` of the main class directories and the compile classpath; the token read in the task action from `CONTRACTBROKER_TOKEN` or `contractbroker.token` (never a task input, never stored by the configuration cache); configuration-cache compatible.
3. Module `java/contract-gradle-marker` (pom packaging): the plugin marker artefact `name.andrealorenzani.contractbroker:name.andrealorenzani.contractbroker.gradle.plugin` that points to the plugin artefact (what `plugins { id(...) }` resolves). Both modules are in the reactor and in the release artefact zip of CI.
4. Kotlin (REQ-165, ADR-200): no change to the reader of compiled classes; `kotlinx-metadata-jvm` 0.9.0 (Apache-2.0, `contract-analysis` runtime) reads `@Metadata` to get the return type of `suspend` functions and the nullability used for the DTO schema. Kotlin sources are not read. Gradle's `build/classes/kotlin/main` is an input like `build/classes/java/main`. Maven projects with Kotlin compiled to `target/classes` also gain the metadata reading.
5. Tests: Gradle TestKit (`dev.gradleplugins:gradle-test-kit` 8.11.1, test scope) runs the plugin on fixture projects with Groovy and with Kotlin build scripts, against a local HTTP stub of the broker (publish and verify); configuration-cache run (`--configuration-cache`) twice, checks the token is absent from `.gradle/configuration-cache`; Gradle 8.11.1 and one 9.x distribution (both as TestKit versions in the CI matrix). Kotlin fixture: a Gradle project with the `org.jetbrains.kotlin.jvm` plugin (test-time only, Apache-2.0) with a `suspend` controller, a data class DTO and a companion `const val` path; expected schema equal to the Java fixture. Shared runner tests in `contract-runner` for both plugins.

Tests per REQ: REQ-164 Gradle TestKit groovy and kotlin scripts, publish and verify, configuration cache; REQ-165 Kotlin fixture schema and suspend return types.

## Batch 6 — outage over MCP (REQ-166, ADR-201)

Steps:
1. Move the body of the REST outage handler (REQ-065) into `api::outage::declare(state, token, service)`; the REST route and the MCP tool both call it (no second copy).
2. MCP tool `declare_outage` (`src/mcp.rs`): the service name; the team token in `Authorization` (same rule as REQ-058 and REQ-031); answer JSON `{"affectedComponents": [...]}` in the REQ-065 shape; the outage history entry as the REST call writes it.
3. Tests: MCP and REST give the same answer for the same service; a token of another team is refused; the history has one entry per call; MCP tool list contains `declare_outage`.

## Batch 7 — documents, packaging, page (no separate REQ; REQ-138 text)

- README: certificate form and renewal, the Gradle snippet with `plugins { id ... version '1.0.1' }`, `caCertificate` list, the MCP outage tool, the one local exception line (REQ-148).
- Project page: `Security` section (REQ-138) rewritten; Downloads unchanged.
- CI `.github/workflows/build.yml`: a Windows job runs the Windows ACL tests (`cargo test` filtered by cfg); the Java job runs the Gradle TestKit tests (network for the Gradle distributions, cached); the release artefact zip includes `contract-runner`, `contract-gradle-plugin` and `contract-gradle-marker`; the Maven Central publish list adds the two new artefacts (the owner's secrets are unchanged).
- Docker: the image is unchanged in content; `docs/architecture-container.md` states the Docker Desktop key rule (ADR-185, mount read-only, key owner-only on the host).
- Examples: versions bumped by `scripts/version.sh`; no new example project in 1.0.1 (a Gradle example is future work unless asked).
- `licence-allowed.txt`: no new licence (Apache-2.0 and MIT already listed; check `gradle-api`, `gradle-test-kit`, `kotlinx-metadata-jvm`, `kotlin-gradle-plugin` in the third-party report).

## Test matrix summary

- Rust: unit tests in each new module; API tests for `src/api/certificates.rs`, `src/api/outage.rs`, the sign-in and registration paths; store conformance for digests and the address tally in every engine; `cfg(windows)` tests on the Windows CI job.
- Java: JUnit in `contract-runner`, `contract-analysis` (Camel 3, YAML, ahc, Kotlin metadata), `contract-maven-plugin` (`caCertificate` list), `contract-gradle-plugin` (TestKit).
- Feature coverage: every REQ in batches 1 to 6 needs `// covers: REQ-NNN` on at least one test; REQ-089 and REQ-150 may be marked `implemented` only when their platform tests exist and run.

## Crates and libraries

Rust (new):
| Crate | Version | Licence | Why | Scope |
|---|---|---|---|---|
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 | Windows security API for the key DACL (ADR-186); MSRV 1.85 is within 1.100 | `[target.'cfg(windows)'.dependencies]`, features `Win32_Foundation`, `Win32_Security`, `Win32_Security_Authorization`, `Win32_System_Threading` |

No other Rust crate: rcgen (renewal from the key), x509-parser (days left), rustls (reload), sha2 (digests), serde_json (canonical JSON) are in use.

Java (new):
| Artefact | Version | Licence | Scope | Why |
|---|---|---|---|---|
| `dev.gradleplugins:gradle-api` | 8.11.1 | Apache-2.0 | `contract-gradle-plugin`, compileOnly | the Gradle plugin API; provided by Gradle at run time |
| `dev.gradleplugins:gradle-test-kit` | 8.11.1 | Apache-2.0 | `contract-gradle-plugin`, test | TestKit fixtures |
| `org.jetbrains.kotlin:kotlin-gradle-plugin` (Kotlin JVM plugin) | pinned at build | Apache-2.0 | test only (fixture project) | Kotlin fixture |
| `org.jetbrains.kotlinx:kotlinx-metadata-jvm` | 0.9.0 | Apache-2.0 | `contract-analysis`, runtime | `suspend` return types and nullability (ADR-200) |
| `org.apache.camel:camel-core`, `camel-http`, `camel-ahc`, `camel-yaml-dsl`, `camel-xml-jaxb` | 3.22.4 | Apache-2.0 | `contract-analysis`, test | Camel 3 fixtures |

Gradle plugin runtime: the same shaded set as the Maven plugin (`contract-analysis`, `contract-broker-client`, `contract-core`, `contract-runner`, ASM 9.11.1 BSD-3-Clause, Jackson, swagger-models), relocated with `maven-shade-plugin` as ADR-132 does for Maven, so the Gradle and Gradle-plugin class loaders do not clash.

Licences: all Apache-2.0, MIT or BSD-3-Clause, compatible with GPL-3.0-only and listed in `java/licence-allowed.txt`.

## Security (threat model additions)

- Set-up token: leaks through the process list (opener argument) and the environment today; 1.0.1 removes both (REQ-089). Residual: the token file or the opener page is readable by the operator only (Unix `0600`, Windows ACL of ADR-186); browser history keeps the file URL and the broker URL with the token (option B, owner decision).
- Sign-in: admin accounts cannot be locked out by their own failures (REQ-155); an address lock can still hit every user behind one proxy (accepted, stated on the page).
- Forwarded addresses: honoured only from trusted peers; the rightmost untrusted entry is used (no client-chosen address is trusted).
- Authority key `tls/ca.key`: never served, never in a response, kept owner-only; a renewal reuses it, so a leaked key stays leaked (no revocation, as before). The page offers only `ca.crt`.
- Reload: reads the configured paths only; the page cannot point the broker to other files except through the settings the owner already edits (REQ-051, audited by REQ-090).
- Gradle: the token is read in the action and never serialised into the configuration cache (ADR-199); the plugin runs inside the Gradle build of the user (same trust as the Maven plugin).
- YAML: tree reading, no object construction, size cap (ADR-194).
- Windows: the ACL code is one module with `unsafe` limited to the Windows calls and tests on the Windows runner (ADR-186).
- Docker Desktop: the key check is relaxed only in the container and only when the owner uid differs; the host keeps the owner-only rule (ADR-185).

## NFR targets for 1.0.1 (assumptions, to measure)

- Certificate make or renew (ECDSA P-256): under 1 s (assumption, as 0.6.1 command).
- Reload on the configuration page: under 1 s; no connection dropped (existing connections keep their certificate).
- Sign-in p95 still under 300 ms: the address tally adds one store call per sign-in attempt (measure with `scripts/measure.sh`).
- Map and API pages: derivation of `apiVersion` is O(path length); p95 targets of 0.4.1 unchanged (read p95 under 200 ms; map p95 under 300 ms).
- Republish of an unchanged 500-service version: no write; one digest per publish (under 5 ms, assumption).
- Gradle plugin publish and verify: same analysis target as Maven (under 60 s for 500 classes).
- Binary size: the Rust binary grows by the `windows-sys` Windows-only code, nothing on Linux (check the 0.6.0 limit of 1.3 MB in `docs/architecture-measures.md`).

## Migrations of stored data

- PostgreSQL `0008_digests.sql`, MySQL `0005_digests.sql`, SQLite `0005_digests.sql`: nullable digest columns on `service_versions`; no backfill (lazy digest, ADR-193). Rollback: none needed (columns unused by 1.0.0 code).
- Key-value engines: optional field in the version record; absent reads as null.
- Settings file: new `trusted_proxies` key, default empty; the 0.6.1 files read unchanged.
- Key files: 0.6.1 keys keep working; the Windows rule accepts the default profile ACL (SYSTEM and Administrators ignored); new files get the protected DACL.
- No change to stored client definitions (`schemaVersion` 1; `camel-ahc` is a new `library` string); no change to the broker API paths.

## Impact (summary)

- Docker: runtime files unchanged; the key rule of ADR-185 documented.
- CI: Windows job for ACL tests; Gradle TestKit in the Java job; artefact zip and Maven Central publish list grow by two artefacts.
- Examples: versions only.
- README: rewritten sections listed in batch 7 (no AI or workflow terms).
- Page: Security section (REQ-138); Downloads unchanged.

## Risks

- Gradle plugin distribution: Maven Central only (owner decision, ADR-197); no Gradle Plugin Portal in 1.0.1.
- Set-up token page (ADR-187, owner decision B): the README and the launcher page describe the page and its deletion at stop; no paste step.
- Trusted proxies at next start: a changed list needs a restart (REQ-051 rule); the page says so.
- Per-address sign-in lock behind a shared proxy (above).
- `caCertificate` comma list: a path containing a comma is not supported (documented; a list in XML is the future form if asked).
- Kotlin metadata: suspend and nullability from `@Metadata` depend on the Kotlin version (tested with the fixture only; Kotlin 2.x).
- Gradle API version: `8.11.1` is the latest on Maven Central through `dev.gradleplugins`; Gradle 9 compatibility is tested by TestKit, not by the API jar.
- Camel 3 standalone: Camel 3 APIs differ in details from 4 (route builder, REST DSL); fixture tests only; Camel 3 EOL is the owner's call.
- The Docker Desktop relaxation (ADR-185) is a judgment; the container logs the rule so an operator can see it.
- Safari and browsers: unchanged from 0.6.1 (ADR-178, ADR-180), still to check by hand (roadmap).

## Ordered implementation (for the Principal Engineer)

1. Batch 1 in full (no open question).
2. Batch 2 (steps 1 to 3), then the tests of batch 2.
3. Batch 3 (steps 1 to 4).
4. Batch 4 (steps 1 to 3); batch 5 step 1 (runner extraction) before step 2 (Gradle plugin); batch 5 step 4 (Kotlin metadata) before the Gradle Kotlin fixture.
5. Batch 6.
6. Batch 7: README, page, CI, docs; the Principal Engineer runs the quality suite once at the end (rule 7).
7. Documenter after each part (rule 1).

## Decided by the owner (1.0.1 REFINE; no open question)

- Set-up token (ADR-187, option B): owner-only local page `setup-open.html` in the settings folder, deleted when the broker stops; it redirects to the broker with the token in the fragment; the opener receives only the file path.
- Gradle plugin distribution (ADR-197, option A): Maven Central only; no Gradle Plugin Portal.

## Future work (not in 1.0.1)

- Browser checks by hand (Safari over plain loopback, certificate acceptance): roadmap, not a code item.
- Gradle example project; Gradle Plugin Portal (not chosen, ADR-197).
- `Forwarded` (RFC 7239) header and CIDR entries in the trusted-proxy list.
- Certificate revocation; OCSP (roadmap "later").
- Supply-chain gate REQ-088 and REQ-108 stay outside 1.0.1 (owner).
