# Architecture: quality and dependencies

## Non-functional targets (0.0.1)

Targets are goals to check later; none is measured yet.

| Area | Target |
|---|---|
| Broker read latency | p95 under 200 ms for 1,000 services with 10 versions each, on a 2-vCPU server with a local PostgreSQL |
| Broker write latency | p95 under 500 ms for a 1 MiB document |
| Body size | 10 MiB maximum per request (configurable); larger is refused with 413 |
| Concurrency | the broker serves 50 concurrent clients without errors at the target above (assumption) |
| Plugin analysis | under 60 s for a project of 500 classes (assumption) |
| Plugin verification | under 30 s of its own work, excluding the network time to the broker (assumption) |
| Reliability | data survives a restart (PostgreSQL); a failed write is not half-applied (one transaction per write); the build fails or warns on an unreachable broker by mode (REQ-023) |
| Portability | broker: Linux, macOS, Windows (release executables in CI); plugin: any JDK 17 or later |
| Maintainability | line coverage of the Rust library at least 85 percent; of the Java modules at least 85 percent; feature coverage 100 percent |
| Observability | structured `tracing` logs at `info` for requests, `warn` for refused writes |

Measured results: [measures](architecture-measures.md).

## Testing approach

- **Rust**: unit tests for `model`, `definitions`, `resolve`, `auth` rules; integration tests for `store` and `api` against a real PostgreSQL started with testcontainers (Docker required, locally and on the CI runner); tests for `admin` through the library, not the binary; the web page tested for escaping and headers. `src/main.rs` is excluded from coverage.
- **Java**: unit tests in `contract-core` (each breaking rule, each check mode); `contract-analysis` tests compile small fixture projects at test time with the JDK compiler API into a temporary directory, on a classpath with Spring Web (test scope), and assert the generated endpoint and client definitions; `contract-broker-client` tests against the JDK `HttpServer` as a fake broker; plugin tests check the configuration rules (token source, branch, modes, Spring Boot version) without a Maven build.
- **Traceability**: each requirement implemented has at least one test annotated `// covers: REQ-NNN` (Rust and Java test sources), checked by `scripts/feature-coverage.sh`.
- No test starts the analysed application or a real Maven build of another project.

## Continuous integration

Existing `.github/workflows/build.yml`: Rust fmt, clippy, tests, coverage gate, feature coverage; the Java job on Temurin 17 (no JDK 21 is installed; the Gradle 8.11.1 tests run on JDK 17 there, ADR-238) with `scripts/java-coverage.sh --fail-under 85` and `mvn deploy` into a local staging repository for the artefacts; release executables for Linux, macOS and Windows on pushes to `main`. The PostgreSQL tests need Docker on the runner (GitHub-hosted Ubuntu runners provide it). From 0.1.0 a `container` job runs on tags `v*` only: it builds the image and pushes it to the GitHub Container Registry with the version and `latest` tags (ADR-055).

## Crate and library shortlist

Rust (versions from the crates.io index on 2026-11-26; the exact versions are checked with `cargo tree` when a crate is added):

| Crate | Version | Licence | Use |
|---|---|---|---|
| axum | 0.8.9 | MIT | HTTP server and routing |
| tokio | 1.54.1 | MIT | async runtime |
| png (dev-dependency, 0.6.0) | 0.18.1 | MIT OR Apache-2.0 | decodes the project page pictures in the tests (MSRV 1.73) |
| tower-http | 0.7.1 | MIT | body limit, timeouts, headers, tracing |
| sqlx | 0.9.1 | MIT or Apache-2.0 | PostgreSQL pool, queries, migrations |
| rmcp | 3.12.1 | Apache-2.0 | MCP server, Streamable HTTP transport, stateless (0.2.0, MSRV 1.88; ADR-079) |
| open | 5.4.5 | MIT | opens the default browser for the launcher (0.2.0, ADR-064) |
| toml | 1.2.3 | MIT or Apache-2.0 | settings file (0.2.0, ADR-069) |
| directories | 6.0.0 | MIT or Apache-2.0 | per-user configuration folder (0.2.0, ADR-069) |
| askama | 0.16.1 | MIT or Apache-2.0 | web page templates |
| serde, serde_json | 1.x, 1.0.154 | MIT or Apache-2.0 | JSON |
| clap | 4.6.10 | MIT or Apache-2.0 | command line |
| tracing, tracing-subscriber | 0.1.44, 0.3.23 | MIT | logs |
| chrono | 0.4.45 | MIT or Apache-2.0 | timestamps |
| sha2 | 0.11.2 | MIT or Apache-2.0 | token hash |
| rand | 0.10.4 | MIT or Apache-2.0 | token bytes from the OS RNG |
| base64 | 0.23.1 | MIT or Apache-2.0 | token encoding |
| thiserror | 2.x | MIT or Apache-2.0 | error types |
| testcontainers | 0.27.3 | MIT or Apache-2.0 | dev: PostgreSQL in tests, pulled by testcontainers-modules 0.15.0, which pins it (ADR-037) |
| testcontainers-modules | 0.15.0 | MIT or Apache-2.0 | dev: PostgreSQL module (postgres and blocking features) |
| tower | 0.5.x | MIT | dev: calling the router in tests |
| argon2 | 0.6.0 | MIT or Apache-2.0 | password hashing, Argon2id (0.1.0; MSRV 1.85; see [accounts](architecture-accounts.md)) |
| tokio-rustls | 0.26.6 | MIT or Apache-2.0 | TLS streams on tokio, HTTPS mode (0.1.0; MSRV 1.71; see [transport](architecture-transport.md)) |
| rustls | 0.23.48 | Apache-2.0 OR ISC OR MIT | TLS 1.3 server configuration, features `ring` and `std` only (0.1.0; MSRV 1.71); its TLS 1.2 code is compiled in through `sqlx`'s `tls12` feature and not offered by the server |
| ring | 0.17.14 | Apache-2.0 AND ISC | cryptographic provider of rustls, already in the tree through sqlx (0.1.0; MSRV 1.66); the rustls provider stays `ring`, see ADR-181 in the architecture notes (0.6.1) |
| rustls-pki-types | 1.16.0 | MIT or Apache-2.0 | certificate and key types, PEM parsing (0.1.0; MSRV 1.60) |
| hyper-util | 0.1.21 | MIT | connection serving for the TLS accept loop, features `server-auto` and `tokio` (0.1.0; MSRV 1.85; already in the tree through axum) |
| rcgen | 0.14.11 | MIT or Apache-2.0 | generates the launcher's local certificate (0.2.0, ADR-083, `ring` backend) and the command's certificate (0.6.1, ADR-173) and the test certificates of the transport tests; `serve` never generates one (MSRV 1.88) |
| container: `rust:1-bookworm`, `gcr.io/distroless/cc-debian12:nonroot` | tags | build image, Apache-2.0 runtime image | container build and runtime (0.1.0; see [container image](architecture-container.md)) |

Java (latest stable on Maven Central on 2026-11-26):

| Artefact | Version | Licence | Use |
|---|---|---|---|
| org.ow2.asm:asm | 9.11.1 | BSD-3-Clause | bytecode reading |
| io.swagger.core.v3:swagger-models | 2.2.55 | Apache-2.0 | OpenAPI model and JSON output; transitive of swagger-parser-v3, not declared directly (ADR-037) |
| io.swagger.parser.v3:swagger-parser-v3 | 2.1.49 | Apache-2.0 | reading and validating OpenAPI 3.x documents, JSON and YAML, of the plugin side |
| io.swagger.parser.v3:swagger-parser-v2-converter | 2.1.49 | Apache-2.0 | converting Swagger 2.0 external files to OpenAPI 3.x (plugin side, `contract-core`, ADR-030); brings the Swagger 2.0 model (dependency tree to check at coding time) |
| com.fasterxml.jackson.core:jackson-databind | 2.23.0 | Apache-2.0 | JSON |
| com.fasterxml.jackson.dataformat:jackson-dataformat-yaml | 2.23.0 | Apache-2.0 | YAML configuration (safe parsing) |
| org.apache.maven:maven-plugin-api, maven-core | 3.9.10 | Apache-2.0 | plugin API, provided by Maven |
| org.apache.maven.plugin-tools:maven-plugin-annotations | 3.15.x (latest) | Apache-2.0 | Mojo annotations, provided |
| org.springframework:spring-web, spring-webmvc | latest 3.x line (to fix at coding time) | Apache-2.0 | test fixtures only |
| org.junit.jupiter:junit-jupiter | 5.14.x (latest) | EPL-2.0 | tests only, not distributed |
| org.jacoco:jacoco-maven-plugin | 0.8.16 | EPL-2.0 | build coverage only, not distributed |
| org.sonatype.central:central-publishing-maven-plugin | 0.12.0 | Apache-2.0 | publishing to Maven Central, release tags only (0.2.0, ADR-080) |
| maven-gpg-plugin, maven-source-plugin, maven-javadoc-plugin | latest 3.x (to fix at coding time) | Apache-2.0 | signing, sources and javadoc jars for Maven Central, `central` profile only (0.2.0) |
| sqlx (features `mysql`, `sqlite`) | 0.9.1 | MIT OR Apache-2.0 | MySQL and SQLite engines (0.3.0); `libsqlite3-sys` bundles SQLite (public domain) |
| scylla | 1.10.0 | MIT OR Apache-2.0 | Cassandra engine, rustls feature, no OpenSSL (0.3.0) |
| redis | 1.8.4 | BSD-3-Clause | Redis engine, tokio and rustls features (0.3.0); 2.0 pre-release not used |
| aws-sdk-dynamodb, aws-config | 1.141.0, 1.13.4 | Apache-2.0 | DynamoDB engine and the default credential chain (0.3.0) |
| uuid | 1.29.3 | Apache-2.0 OR MIT | time-ordered history identifiers, feature `v7` (0.3.0) |

Versions and MSRV of the 0.3.0 crates: `cargo info` at PLAN time (scylla 1.94, aws-sdk-dynamodb 1.94.1, redis 1.88, uuid 1.89, all below the project's 1.100).

Licence check: all distributed libraries are permissive and compatible with GPL-3.0-only. EPL-2.0 (JUnit, JaCoCo) is used only for building and testing and is not part of any artefact.

Not chosen, with reason: a Rust Swagger 2.0 converter (conversion stays on the plugin side, ADR-030), `openapiv3` (OpenAPI 3.0 only, the broker needs no typed model in 0.0.1), `oas3` (OpenAPI 3.1 validation, not needed on the broker side in 0.0.1), `serde_yaml` (unmaintained; YAML is converted on the Java side), `subtle` (0.1.0: CSRF digests compared with `==`; a digest reveals nothing about the token, ADR-044), `cookie` or `axum-extra` (0.1.0: one cookie read and set by hand, fewer dependencies), `tower-sessions` (0.1.0: sessions are a table of the broker, ADR-043), `secrecy` (the broker never holds a clear token after issue), `uuid` (bigserial keys are enough), Spring Boot 2.x libraries (out of scope), Java `ClassFile` API (needs JDK 22 or later and does not target 17), SnakeYAML directly (Jackson YAML brings it).

## MSRV and toolchain

- Rust: edition 2024, `rust-version = "1.100"` in `Cargo.toml` (the project's stated floor); each chosen crate is checked to build on that version (`cargo check` with the pinned lockfile).
- Java: `maven.compiler.release` 17; the build runs with JDK 17 in CI and on the default JDK of the machine locally (JDK 26 early-access on the owner's machine, REQ-194); bytecode stays 17.

## Test determinism and Java coverage (1.1.0)

- Tests that depended on timing (the first sign-in password change of an account, the concurrent replacements of the Cassandra conformance test) use fixed rounds, joins and barriers instead of sleeps (ADR-218).
- Java coverage is one aggregate JaCoCo report over all modules, in the unpublished module `java/contract-coverage` (`report-aggregate`); `scripts/java-coverage.sh` reads it. The 85% gate is unchanged; the figure may fall to the true value, and tests are added to restore it.

## Test suite speed and the default JDK (1.2.1)

- The Java suite runs on the default JDK of the machine (26 early-access on the owner's machine), in the final gate, with bytecode 17 (REQ-194, ADR-241). The Gradle plugin's tests run on the default JDK: the Gradle 9.8.2 leg always, the Gradle 8.11.1 leg too when the default JDK is 23 or earlier (Gradle 8.11.1 runs on JDK 23 at most). On JDK 24 or later the whole test JVM of the 8.11.1 tests runs on JDK 21 (`CONTRACTBROKER_TEST_JDK21_HOME`); without that variable the test fails with a message naming it. Nothing is skipped (ADR-238).
- The Rust suite runs once in the gate, through the instrumented run `scripts/coverage.sh` (as CI does), instead of twice (ADR-239). Every test stays in the gate (owner's answer at REFINE 1.2.1).
- Speed changes are kept only with a measured gain: the gate's steps and each test binary are timed before and after; no test is removed, skipped or filtered, and no threshold changes (REQ-195, ADR-240).
