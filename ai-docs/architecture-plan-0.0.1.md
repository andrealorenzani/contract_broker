# Plan 0.0.1 (for the Principal Engineer)

Read docs/architecture*.md for the design; this file gives the order, the files and the tests. Every implemented REQ needs at least one test annotated `// covers: REQ-NNN` (Rust `src/` or `tests/`, Java `java/**/src/test`). Do not run the suite while coding; run it once at the end (rule 7).

## Step 1 — Rust broker: model, store, migrations (REQ-001, 002, 003, 005, 008, 009)

- Files: `src/model.rs` (validated names), `src/config.rs`, `src/store/mod.rs` (trait), `src/store/postgres.rs`, `migrations/0001_init.sql` (schema of docs/architecture-broker.md § Data model).
- Tests: name validation (valid and invalid cases; `1.0.0-SNAPSHOT` is valid); store integration tests on PostgreSQL via testcontainers: publish then read back, re-publish replaces the document and adds a `publications` row (REQ-008), deployment replaces the previous one (REQ-003), deployment to unknown version refused, data survives reopening the pool (REQ-005), external Swagger row per (service, version, provider) (REQ-009).

## Step 2 — Rust broker: auth and scope (REQ-004, 030, 031)

- Files: `src/auth.rs`, `src/admin.rs` (issue, revoke, grant, list through the same store).
- Tests: missing, unknown and revoked token gives 401; valid token for an out-of-scope service gives 403 for every write kind; grant revoked takes effect at once; token is stored only as hash (the clear value is not in any table, asserted by a query); reads without token succeed.

## Step 3 — Rust broker: API, definitions, resolution, verification store (REQ-001 to 003, 006, 019, 020, 021, 022, 026)

- Files: `src/api.rs`, `src/definitions.rs`, `src/resolve.rs`, `src/store/verification.rs`.
- Tests (axum router with `tower::ServiceExt::oneshot` against PostgreSQL): every route of docs/architecture-broker.md § REST API; body over 10 MiB gives 413; invalid names give 422; Swagger 2.0 document refused with 422 and a message naming the plugin conversion; resolve returns deployed version then latest with `source`; consumers endpoint returns the consumer version deployed to the environment, else latest (REQ-020, REQ-022); verification run with findings stored and listed (REQ-026).

## Step 4 — Rust broker: web page and admin CLI (REQ-007, 030)

- Files: `src/web.rs`, `templates/*.html` (askama), `src/main.rs` (wiring only: `serve` and `admin` subcommands).
- Tests: the pages list services, versions, callers, callees, deployments and results; HTML escaping of a hostile name; CSP and nosniff headers present; admin CLI functions (team add, grant, issue prints a token once, revoke, list never prints a token).

## Step 5 — Java parent and contract-core (REQ-018 to 020 rules, REQ-024, 025, 029)

- Files: `java/pom.xml` (parent, Java 17, JUnit 5, JaCoCo), `java/contract-core/**`: client definition model with `schemaVersion` 1 (Jackson), `Finding`, `CheckMode` (fail, warn, ignore), breaking-change rules, OpenAPI reading (JSON and YAML), Swagger 2.0 to OpenAPI 3.x conversion with warnings (ADR-030), OpenAPI comparison.
- Tests: one test per REQ-025 rule (breaking and non-breaking cases), path parameters compared by position, check modes mapping to outcome, JSON round trip of the client definition; Swagger 2.0 JSON and YAML fixtures convert to a document whose `openapi` starts with "3." and whose references point to `#/components/schemas/`; OpenAPI 3.0 and 3.1 documents, JSON and YAML, are read unchanged; an unknown format gives an error; conversion warnings are returned.

## Step 6 — Java contract-analysis (REQ-011, 012, 013, 014, 028)

- Files: `java/contract-analysis/**`: bytecode reader (no class loading), endpoint extractor (Spring MVC), schema builder, one detector per library (RestTemplate, RestClient, WebClient, OkHttp, OpenFeign, @HttpExchange), symbolic evaluator (depth 3), configuration reader (properties, YAML safe, `${key:default}`), `@ContractProvider` nearest wins, unresolved reporting with location.
- Tests: fixture projects compiled at test time (javax.tools) on a Spring Web test classpath; one fixture per library and per configuration source; nearest annotation wins; a computed URL gives an unresolved entry; a Jackson-annotated DTO gives the JSON names; a static initialiser in a fixture is never executed (a fixture writes a marker file if run).

## Step 7 — Java contract-broker-client (REQ-004, 010, 020, 021, 022, 023, 026, 009)

- Files: `java/contract-broker-client/**`: publish endpoints and clients, resolve endpoints, consumers, external Swagger (OpenAPI 3.x JSON), post verification run; token sent only in `Authorization`; timeouts; `IOException` mapped to "unreachable broker" (REQ-023).
- Tests: against the JDK `HttpServer` as a fake broker: correct paths, methods, bearer header; token never in exception messages; unreachable broker maps to the unreachable outcome.

## Step 8 — Java contract-maven-plugin (REQ-010, 015, 016, 017, 018, 023, 024, 027)

- Files: `java/contract-maven-plugin/**`: `PublishMojo` (package phase), `VerifyMojo` (test phase), configuration class (broker URL, service, environment, modes, branch, switch, token source), Spring Boot version check from the resolved `spring-boot` artefact, branch from `contractbroker.branch` or `.git/HEAD`, insecure HTTP refusal (`contractbroker.allowInsecureHttp`); external files (`externalSwaggers`, provider to file path) read by `contract-core` and uploaded after endpoints and clients; a file that fails fails the publish.
- Tests: configuration rules without a Maven build (token from env and property, never from POM; default modes fail; branch rules; non-3.x project refused with message; http refused unless opted in; each mode maps to its outcome; a Swagger 2.0 YAML external file is uploaded as OpenAPI 3.x JSON after endpoints and clients; an unconvertible file fails the publish and is not uploaded; the version `1.0.0-SNAPSHOT` is sent as it is, REQ-032).

## Step 9 — Quality gates and documentation hooks

- Files: `.github/workflows/build.yml` (already runs the Java job; adjust module names only if needed), `scripts/feature-coverage.sh` must find Java annotations.
- Run the suite once at the end: fmt, clippy, cargo test, coverage 85 (Rust), feature coverage 100 percent, `scripts/java-coverage.sh --fail-under 85`, version check (`scripts/version.sh check` and the pom version).
- Check that `cargo check` succeeds with `rust-version` 1.100 and that each crate's MSRV is compatible (ADR-001 risk).

## Test environment notes

- Rust PostgreSQL tests need Docker (testcontainers). CI on GitHub Ubuntu runners has Docker.
- Java: JDK 17 for the build in CI; locally use JDK 21 (`~/.sdkman/candidates/java/21-tem`) with `maven.compiler.release` 17. Do not build with JDK 26-ea.
- No local PostgreSQL server is needed: testcontainers starts one.
