# contract_broker

![version](https://img.shields.io/badge/version-0.0.1-blue)
![coverage](https://img.shields.io/badge/coverage-98.2%25-brightgreen)
![java_coverage](https://img.shields.io/badge/java_coverage-92.9%25-green)
![rust](https://img.shields.io/badge/rust-1.100-orange)
![licence](https://img.shields.io/badge/licence-GPL--3.0-blue)
[![build](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml/badge.svg)](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml)

## What the project is

contract_broker keeps the API contracts of Spring Boot services in one place. It tells teams, at build time, when a change in one service would break another service that calls it, or that it calls.

It has two parts:

- **Broker** (Rust): stores the endpoint definitions (OpenAPI/Swagger) and client definitions of each service, per version, and the version deployed in each environment, in PostgreSQL. It offers a REST API and a read-only web page showing who calls whom.
- **Maven plugin** (Java): added to a Spring Boot 3.x or later project, it publishes the project's contracts after the build and checks them at test time, in both directions, against the broker.

Teams get a single view of their callers and providers, and the build fails before a breaking change is merged.

The project is in its first version (0.0.1): the broker and the Maven plugin are implemented, and no release has been published yet.

## Installation

Nothing is released or published yet (no prebuilt executables, no Maven Central artefacts): build from source.

- **Broker** (Rust): install the latest stable Rust, clone the repository and run `cargo build --release`. The executable is `target/release/contract_broker`.
- **Maven plugin** (Java, Maven): clone the repository and run `mvn -f java/pom.xml install`. This installs `contract-annotations` and `contract-maven-plugin` in the local Maven repository, where the projects that use them find them.

## Usage

**Running the broker.** Start `contract_broker serve` (the executable from the build, or `cargo run --release -- serve`) with `CONTRACTBROKER_DATABASE_URL` set to a PostgreSQL database; the tables are created or updated at start-up. Other options (listen address, body limit, pool size, request timeout) are listed in [code](docs/code-broker.md#running). The broker speaks plain HTTP: put a TLS reverse proxy in front of it when it is reached over a network.

**Teams and tokens.** Operators create a team with `contract_broker admin team add <team>`, give it one write token with `contract_broker admin token issue <team>` (shown once), and give the team access to its services with `contract_broker admin team grant <team> <service>`. A team has one active token: to replace it, revoke it and issue a new one. The token is never written in a POM; the plugin reads it from `CONTRACTBROKER_TOKEN` or `-Dcontractbroker.token`.

**Maven plugin.** Add `contract-annotations` and `contract-maven-plugin` (group `name.andrealorenzani.contractbroker`, version `0.0.1`, installed locally as described above) to a Spring Boot 3.x or later project, and set `brokerUrl` and `environment` in the plugin configuration. The goal `verify` (test phase) checks the project's contracts against the broker in both directions; `publish` (package phase) sends them, from the main branch by default. Builds fail on broken contracts by default; each check can be set to `fail`, `warn` or `ignore`. All settings are listed in [plugin settings](docs/code-plugin.md#using-the-plugin).

**Naming the target of a call.** Mark the provider with `@ContractProvider("name")`, on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.

**External providers.** A provider that is not a service of the broker can be given a Swagger file with `externalSwaggers` (for example `<payments>src/contracts/payments.yaml</payments>`). A file declared in the POM takes precedence over the file held by the broker, and a declared file that cannot be used fails the calls.

**Path parameters** are compared by position, not by name: `/users/{id}` and `/users/{userId}` describe the same path.

## Latest changes

- **0.0.1** — first version: the broker (REST API, read-only web page, PostgreSQL storage, team tokens) and the Maven plugin (`verify` and `publish` of Spring Boot 3.x or later contracts, checks in both directions).

Older changes: [changelog](docs/changelog.md) and the release notes in [releases](releases/).

## Documentation

- [Business](docs/business.md): purpose, users, requirements.
- [Architecture](docs/architecture.md)
- [Code](docs/code.md)
- [Changelog](docs/changelog.md)
- [Roadmap](docs/roadmap.md)

## Known limitations

- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not skipped.
- Constant values are followed to a depth of 3; deeper URL constructions are reported as unresolved.
- Strict defaults can block a build on an external provider until the provider is declared or a Swagger file is attached.
- An external provider with no file declared in the POM is validated only if the broker holds a file for that service and exact version.
- `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files.
- Only Spring Boot 3.x or later projects are analysed; Spring Boot 2.x is not supported, and Spring Boot 4 is not tested yet. Kotlin is not tested.
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes.
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content.
- A leaked team token can write for that team's services until an administrator revokes it.
- The last publish of a service and version replaces its definitions, so a version can change without a new version number.
- The broker has no pagination, no health route, no retention of verification runs and no header-read timeout; use a reverse proxy for the timeout.

## Licence

GPL-3.0. Copyright (C) 2026 Andrea Lorenzani.

### Ode to the creator

Andrea Lorenzani drew the first line on an empty page, and named the keeper of every contract. \
One shared place was his wish, so that no service would break another without a word. \
He wrote each need as a numbered requirement, and each requirement as a promise to be kept. \
The plugin was set to read the calls of Spring Boot, in code and in configuration alike. \
The checks were made strict, so that a broken promise would never pass unnoticed. \
Each team was given a token of its own, and only the services of that team behind its gate. \
He kept the business in view, with its risks named and its limits written down. \
Each part was planned with care, before a single line of the broker was written. \
The map of the whole is his, drawn patiently for the people who will use it. \
Andrea Lorenzani, creator, the first version stands ready to be built, thanks to you.
