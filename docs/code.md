# Code

How the code is organised, built, tested and run.

## Sub-documents

- [Broker](code-broker.md): Rust modules, configuration, running it, administration.
- [Maven plugin](code-plugin.md): Java modules, plugin settings, how the analysis works.

## Layout

| Path | Content |
|---|---|
| `src/`, `templates/`, `migrations/`, `build.rs` | the broker (Rust library and a thin `src/main.rs`) |
| `tests/broker/` | broker integration tests against PostgreSQL |
| `java/` | the Maven build of the plugin (five modules) |
| `scripts/` | version, coverage and consistency scripts |
| `.github/workflows/` | CI: checks, executables, Maven artefacts |

## Requirements to build and test

- Latest stable Rust (`rust-version` 1.100).
- JDK 17 or later and Maven 3.9 (CI uses JDK 17). The Java code is compiled for Java 17.
- Docker, for the broker tests: they start a `postgres:17-alpine` container and remove it when they end.

## Commands

| Task | Command |
|---|---|
| Build the broker | `cargo build --release` |
| Build the plugin | `mvn -f java/pom.xml package` |
| Install the plugin locally | `mvn -f java/pom.xml install` |
| Format and lint | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` |
| Rust tests | `cargo test` |
| Rust line coverage (needs `cargo-llvm-cov`) | `scripts/coverage.sh --fail-under 85` |
| Java tests and line coverage | `scripts/java-coverage.sh --fail-under 85` |
| Every implemented requirement has a test | `scripts/feature-coverage.sh` |
| Same version everywhere | `scripts/version.sh check` |

## Conventions

- Every Rust and Java source file starts with the licence header (`SPDX-License-Identifier: GPL-3.0-only`, copyright).
- No `unsafe` Rust. No panic on user input: names and documents are validated and errors are returned.
- A test names the requirements it covers in a comment: `// covers: REQ-NNN`.
- The project version is changed only with `scripts/version.sh`, which also updates the POMs.
- Coverage is never raised by excluding code; only `src/main.rs`, which wires the library, is left out.

## Testing approach

- Broker: unit tests beside the code; integration tests call the router and the store against PostgreSQL, one database per test in a shared container.
- Plugin: fixture projects written as text in the tests and compiled at test time with the JDK compiler (the helper in `java/contract-analysis/src/fixtures/java`, shared as test source by two modules) against the real Spring, OpenFeign and OkHttp jars; the broker is replaced by a small HTTP server of the JDK. No analysed code is ever run (one test proves it).
- Both sides: `java/contract-core/src/test/resources/client-definition.json` is the client definition format. A Java test writes it and a Rust test accepts it.
