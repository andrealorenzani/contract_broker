# Code

How the code is organised, built, tested and run.

## Sub-documents

- [Code index](code-index.md): every area of the code with its module, main types and functions, tests and requirements.
- [Module architecture](code-architecture.md): how the modules depend on each other, the path of a request, the tasks and the shared state, the plugin flow (diagrams).
- [Broker](code-broker.md): Rust modules, configuration, HTTPS, accounts, administration, patterns.
- [Start, settings, map and MCP](code-start.md): the launcher, the settings file, running without a database, aliases, faults, MCP, the example and Maven Central.
- [Database engines, outages and history](code-storage.md): store modules per engine, settings, key-value rules, routes.
- [Maven and Gradle plugins](code-plugin.md): Java modules, plugin settings, Gradle, Kotlin, how the analysis works.
- [Flutter apps](code-mobile.md): the Dart packages, the command line, the Gradle plugin of the Android build, the example.
- [Camel, HttpClient 5, Retrofit and local HTTPS](code-libraries.md): where the library models are registered, Camel rules and limits, the project gate, the Camel XML reader and its provider link, the skip switches of the goals, the HTTPS checks on localhost, the tests of REQ-017, REQ-116 to REQ-123 and REQ-127 to REQ-130.
- [Interface, splash screen, project page and community files](code-pages.md): the build script and the splash, the page and its pictures, the community documents, the tests of REQ-124 to REQ-126 and REQ-131 to REQ-144.
- [Limits, audit history, certificates and clean-up](code-security.md): sign-in limits, audit, certificate reload, host names, database TLS, supply chain.

## Layout

| Path | Content |
|---|---|
| `src/`, `templates/`, `static/`, `migrations/`, `build.rs`, `assets/images/splash_screen.png` | the broker (Rust library and a thin `src/main.rs`); templates, the page scripts and style, and the migrations are compiled into the binary |
| `tests/broker/` | broker integration tests against PostgreSQL |
| `tests/store_conformance/` | the same behaviour checked on every database engine, and TLS to MySQL, Redis and Cassandra |
| `tests/measure.rs`, `tests/concurrency.rs` | measurements, ignored by `cargo test` and run by their scripts |
| `tests/swagger2.rs`, `tests/fixtures/swagger2/` | Swagger 2.0 files with the OpenAPI the plugin's converter writes, checked by the broker and by `contract-core` |
| `tests/browser/` | the pages in headless Firefox (Node and Playwright, not shipped) |
| `java/` | the Maven build of the Maven and Gradle plugins and their libraries (ten modules and `contract-coverage`, the coverage report) |
| `dart/` | the annotation package and the command line for Flutter apps ([Flutter apps](code-mobile.md)) |
| `example/` | a producer and a consumer Spring Boot project, a Camel producer and consumer (`camel-producer`, `camel-consumer`), and `flutter-app`, the Dart code of an app that calls the producer |
| `scripts/` | version, coverage and consistency scripts |
| `Dockerfile`, `.dockerignore` | the container image of the broker |
| `github_page/` | the project page (static HTML, CSS and pictures) |
| `assets/images/` | the original pictures (the page converts four of them; the splash picture is embedded as delivered) |
| `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `.github/ISSUE_TEMPLATE/` | the community documents |
| `.github/workflows/` | CI: checks, executables, Maven artefacts, and on `v*` tags the container image |

## Requirements to build and test

- Latest stable Rust (`rust-version` 1.100).
- JDK 17 or later and Maven 3.9 or later (CI builds on JDK 17 with the Maven of the GitHub runner). The Java code is compiled for Java 17; the build and tests run on the machine's default JDK, early-access releases included (JDK 26 tried).
- A JDK 21 besides, only when the default JDK is 24 or later: the oldest Gradle of the plugin tests does not start there. `scripts/java-coverage.sh` then uses `CONTRACTBROKER_TEST_JDK21_HOME` or finds an installed one (`JAVA_HOME_21_X64`, SDKMAN, `/usr/lib/jvm`, macOS); `scripts/java-coverage.sh --jdk21` prints its choice, and nothing when the default JDK serves. With plain `mvn verify` set the variable yourself: without it those four tests fail and say so, none is skipped. CI runs every test on JDK 17. The tests download their Gradle versions on first use.
- Docker, for the broker tests: they start containers (`postgres:17-alpine`, `mysql:9.7`, `redis:8-alpine`, `cassandra:5.0`, `amazon/dynamodb-local`) and remove them when they end. A C compiler, for the bundled SQLite and the TLS libraries.
- The development profile optimises `argon2` and `blake2` (password hashing without optimisation would make the tests slow) and keeps only line tables as debug information (the test binaries build about a third faster; set `debug = true` while you use a debugger).

## Commands

| Task | Command |
|---|---|
| Build the broker | `cargo build --release` |
| Build it with chosen database engines only | `cargo build --release --no-default-features --features sqlite` ([engines](code-storage.md#engines)) |
| Build the container image | `docker build -t contract_broker .` |
| Build the plugins | `mvn -f java/pom.xml package` |
| Install the plugin locally | `mvn -f java/pom.xml install` |
| Build an example without a broker | `mvn -f example/producer/pom.xml package -Dcontractbroker.skip=true` |
| Format and lint | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` |
| Rust tests while developing | `cargo test <name>` |
| All Rust tests with line coverage, in one run (needs `cargo-llvm-cov`) | `scripts/coverage.sh --fail-under 85` |
| Java tests and line coverage (all modules aggregated) | `scripts/java-coverage.sh --fail-under 85` |
| Dart checks, then Dart tests and line coverage (needs a Dart SDK) | `scripts/dart-check.sh`, `scripts/dart-coverage.sh --fail-under 85` |
| Every implemented requirement has a test | `scripts/feature-coverage.sh` |
| Same version everywhere | `scripts/version.sh check` |
| Libraries and timeline of the project page | `scripts/page-data.py` ([project page](code-pages.md#project-page)) |
| Pages in headless Firefox (after `cargo build`) | in `tests/browser`: `npm ci`, `npx playwright install firefox`, `npx playwright test` |
| Example producer and consumer against a broker | `scripts/example-run.sh` (port 18090, or `EXAMPLE_PORT`) |
| Response times against the targets | `scripts/measure.sh`, writes [measures](architecture-measures.md) |
| Simultaneous writes on Redis and DynamoDB Local | `scripts/concurrency.sh`, same document |
| Pull the test images, three attempts | `scripts/pull-images.sh` |
| Advisories and licences | `cargo deny check advisories licenses`; Java: `scripts/licence-check.sh` after the licence report |

## Maven downloads in CI

The Java job also caches the Gradle distributions. The job `windows-keys` runs the key file tests on Windows.

Maven Central limits the shared addresses of GitHub runners (HTTP 429). The jobs of the workflow that run Maven (`advisories`, `example`, `java`, `maven-central`) protect themselves as follows; none of this changes a local build or how users of the plugin resolve artefacts:

- `java/ci-settings.xml` asks Google's mirror of Maven Central first. Maven Central stays behind it and serves what the mirror cannot. A wrong checksum from the mirror is refused. The jobs copy it to `~/.m2/settings.xml`, except `maven-central`: there that file holds the publishing credentials written by `setup-java`, so the mirror is passed as global settings (`mvn -gs java/ci-settings.xml`) and Maven merges the two.
- `MAVEN_OPTS` repeats a refused download 5 times instead of 3, with the property names of Maven 3.9 and of 3.10.
- The Java job caches the local repository: an older cache is restored when the POMs change, and what was downloaded is saved also when the job fails. The project's own artefacts are not cached.

## Conventions

- Every Rust, Java and Dart source file starts with the licence header (`SPDX-License-Identifier: GPL-3.0-only`, copyright; `BSD-3-Clause` in `dart/contract_broker_annotations`).
- No `unsafe` Rust, except the Windows access list calls in `transport/windows_acl.rs`, each with its justification. No panic on user input: names and documents are validated and errors are returned.
- A test names the requirements it covers in a comment: `// covers: REQ-NNN`.
- The project version is changed only with `scripts/version.sh`, which also updates the POMs.
- Coverage is never raised by excluding code; only `src/main.rs`, which wires the library, is left out.

## Testing approach

- The full suite runs each test once: the Rust tests in the instrumented coverage run (no separate `cargo test`), the Java tests in one `mvn clean verify` with modules in parallel (`-T 1C`).
- Broker: unit tests beside the code; integration tests call the router and the store against PostgreSQL, one database per test in a shared container. Transport tests open real sockets, with test certificates generated by `rcgen`. `tests/broker/delivery.rs` reads the Dockerfile, `.dockerignore`, the workflow and the CI Maven settings; it does not build the image.
- HTTPS: `tests/broker/transport.rs` (address rules, plain listener, real HTTPS connections) and `tests/broker/certificate.rs` (the command, the files, a rustls client with `ca.crt` as the only anchor). Brokers in tests start with a pair made by `rcgen` (`support::tls_pair`) or, for plain behaviour, on `127.0.0.1`. Every TLS client and server of the broker and of its tests takes its cryptography from `transport::crypto_provider` (*ring*).
- Database engines: `tests/store_conformance/` starts each server in a container; the Cassandra node skips the ring wait of a cluster (`engines::CASSANDRA_ENV`), so it is ready in seconds.
- Every `cargo test` check of a page script is a check of its text; filtering and grouping on the map have no JavaScript test.
- The page scripts: Rust tests check that they use only elements that exist, call every configuration route and never write HTML; `tests/browser/` runs the configuration, set-up, map, API, reference, service and history pages in headless Firefox (its own CI job) and fails on a script error or a missing field.
- The TLS tests make their own certificate authority. Redis and Cassandra trust the system store, so their client runs as a child process of the test with `SSL_CERT_FILE`.
- Plugin: fixture projects written as text in the tests and compiled at test time with the JDK compiler (the helper in `java/contract-analysis/src/fixtures/java`, shared as test source by two modules) against the real Spring, OpenFeign and OkHttp jars; the broker is replaced by a small HTTP server of the JDK. No analysed code is ever run (one test proves it).
- Files that are not code are tested as text: `tests/community_files.rs`, `tests/project_page.rs` (the project page against the changelog, `Cargo.lock` and the POMs) and `tests/page_pictures.rs` (decodes the page pictures with the `png` crate); the splash list is compared with the changelog in `src/splash.rs`.
- Both sides: `java/contract-core/src/test/resources/client-definition.json` is the client definition format. A Java test writes it and a Rust test accepts it.
