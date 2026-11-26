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

## Testing approach

- **Rust**: unit tests for `model`, `definitions`, `resolve`, `auth` rules; integration tests for `store` and `api` against a real PostgreSQL started with testcontainers (Docker required, locally and on the CI runner); tests for `admin` through the library, not the binary; the web page tested for escaping and headers. `src/main.rs` is excluded from coverage.
- **Java**: unit tests in `contract-core` (each breaking rule, each check mode); `contract-analysis` tests compile small fixture projects at test time with the JDK compiler API into a temporary directory, on a classpath with Spring Web (test scope), and assert the generated endpoint and client definitions; `contract-broker-client` tests against the JDK `HttpServer` as a fake broker; plugin tests check the configuration rules (token source, branch, modes, Spring Boot version) without a Maven build.
- **Traceability**: each requirement implemented has at least one test annotated `// covers: REQ-NNN` (Rust and Java test sources), checked by `scripts/feature-coverage.sh`.
- No test starts the analysed application or a real Maven build of another project.

## Continuous integration

Existing `.github/workflows/build.yml`: Rust fmt, clippy, tests, coverage gate, feature coverage; the Java job on Temurin 17 with `scripts/java-coverage.sh --fail-under 85` and `mvn deploy` into a local staging repository for the artefacts; release executables for Linux, macOS and Windows on pushes to `main`. The PostgreSQL tests need Docker on the runner (GitHub-hosted Ubuntu runners provide it).

## Crate and library shortlist

Rust (versions from the crates.io index on 2026-11-26; the Principal Engineer checks the exact versions with `cargo tree` when adding them):

| Crate | Version | Licence | Use |
|---|---|---|---|
| axum | 0.8.9 | MIT | HTTP server and routing |
| tokio | 1.54.1 | MIT | async runtime |
| tower-http | 0.7.1 | MIT | body limit, timeouts, headers, tracing |
| sqlx | 0.9.1 | MIT or Apache-2.0 | PostgreSQL pool, queries, migrations |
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

Licence check: all distributed libraries are permissive and compatible with GPL-3.0-only. EPL-2.0 (JUnit, JaCoCo) is used only for building and testing and is not part of any artefact.

Not chosen, with reason: a Rust Swagger 2.0 converter (conversion stays on the plugin side, ADR-030), `openapiv3` (OpenAPI 3.0 only, the broker needs no typed model in 0.0.1), `oas3` (OpenAPI 3.1 validation, not needed on the broker side in 0.0.1), `serde_yaml` (unmaintained; YAML is converted on the Java side), `subtle` (no secret comparison in code: lookup by hash), `secrecy` (the broker never holds a clear token after issue), `uuid` (bigserial keys are enough), Spring Boot 2.x libraries (out of scope), Java `ClassFile` API (needs JDK 22 or later and does not target 17), SnakeYAML directly (Jackson YAML brings it).

## MSRV and toolchain

- Rust: edition 2024, `rust-version = "1.100"` in `Cargo.toml` (the project's stated floor); the Principal Engineer confirms that each chosen crate builds on that version (`cargo check` with the pinned lockfile).
- Java: `maven.compiler.release` 17; the build runs with JDK 17 in CI and with JDK 21 locally (the default JDK 26 early-access is not used for the build).
