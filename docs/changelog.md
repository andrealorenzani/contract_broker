# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 0.3.0 — 2026-12-05 19:20 +0000
### Added
- Business requirements for the fourth version (REQ-062 to REQ-071, implemented): six database engines (MySQL, PostgreSQL, Cassandra, DynamoDB, Redis, SQLite) and an in-memory store, with the database created when missing (`docs/business-storage.md`); an endpoint for a service that goes down, with the affected services and their severity, and a `severity` on `@ContractProvider` (`docs/business-map.md`, `docs/business-plugin.md`); an audit history of declared outages and broken contracts (`docs/business-history.md`).
- Architecture of the fourth version (`docs/architecture-storage.md`, `docs/architecture-outage.md`, `docs/architecture-history.md`): the engines behind the store traits, database creation, the key-value layout, the outage endpoint with the affected components and the severity of calls, and the audit history with paging; built, decisions ADR-086 to ADR-098 (deviations as built in ADR-099).

- Code for the fourth version (REQ-062 to REQ-071): six database engines (PostgreSQL, MySQL, SQLite, Cassandra, DynamoDB, Redis) and an in-memory store, usable on loopback only, with the database created when missing; the outage endpoint `POST /api/v1/services/{service}/outage`, which answers with the affected components and their severity, and `severity` on `@ContractProvider`; the audit history of outages and broken contracts, with its REST routes and the `/history` page; delivers the roadmap item fault history.

### Security
- A database address that reaches another machine must use TLS. The operator opts out explicitly with `--database-allow-unencrypted` or `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, or with the matching option of the set-up screen or of `config database set`.

### Changed
- Upgrade from 0.2.0: an existing database URL to a remote PostgreSQL without TLS, and a settings file that points to one, need the opt-out (`allow_unencrypted` in the settings file); Cassandra nodes must advertise an address the broker can reach (`broadcast_rpc_address`).
- Quality: feature coverage 71/71, line coverage 96.6% (Rust) and 92.9% (Java).

## 0.2.0 — 2026-12-05 11:07 +0000
### Added
- Code for the third version (REQ-046 to REQ-061): the double-click start with the browser interface over local HTTPS, the database set-up and the settings file, the broker without a database, service aliases with `@ContractServiceName`, the interaction map with faulty services and notifications on the page, the REST API and MCP, the command-line equivalents of the administration actions, the `example/` folder, and the Maven Central publishing at release tags.
- Business requirements for the third version (REQ-046 to REQ-061, implemented): double-click start that opens the broker's user interface in the browser, a set-up screen for the database and the other settings, the database shown on every page, a broker that runs without a database (warning, and API and MCP calls return an error), command-line equivalents of every administration action, and settings saved in a local settings file (`docs/business-start.md`).
- Business requirements for service aliases (`@ContractServiceName`, and `@ContractProvider` accepting a name or an alias), the interaction map on the broker page, and faulty services with red and yellow notifications through the page, the REST API and MCP (`docs/business-map.md`).
- Business requirements for the example producer and consumer in `example/` and for the publication of the Java artefacts to Maven Central at a release (`docs/business-distribution.md`).
- Architecture of the start, map and distribution features (`docs/architecture-start.md`, `docs/architecture-map.md`, `docs/architecture-distribution.md`): the double-click launcher serves the user interface over HTTPS with a locally generated certificate, macOS and Windows get plain executables, and the Java artefacts can go to Maven Central at release tags through the Sonatype Central Portal.

### Changed
- Quality: feature coverage 61/61, line coverage 96.7% (Rust) and 92.9% (Java); README and usage details updated for the new features.
- Scope and out-of-scope lists of 0.2.0 in `docs/business.md`; the configuration page requirements in `docs/business-ui.md` updated for the new set-up screens.

### Workflow
- The version script also updates and checks the example projects; the build compiles them and publishes the Java artefacts to Maven Central on release tags only.

## 0.1.1 — 2026-11-26 21:30 +0000
### Fixed
- Continuous integration: the Java job no longer fails when Maven Central rate-limits downloads (HTTP 429). It restores and saves the Maven dependency cache more robustly, tries Google's mirror of Maven Central before Central (CI only; plugin users are not affected) and retries refused downloads more often. Not user-facing; details in `docs/code.md`, "Maven downloads in CI".
- Quality: feature coverage 45/45, line coverage 98.1% (Rust) and 92.9% (Java), unchanged.

## 0.1.0 — 2026-11-26 21:05 +0000
### Added
- Business requirements for the second version (REQ-033 to REQ-045): accounts with four roles (`untrusted`, `reader`, `writer`, `admin`), registration and an initial administrator; a configuration page for every runtime setting; a container image published to the GitHub Container Registry. The web page needs a sign-in, the REST API stays open to reads, and each team keeps one write token (REQ-030). The broker serves HTTPS itself when given a certificate and key; without them it serves plain HTTP on a loopback address only, and credentials are never sent in clear (REQ-043 to REQ-045). Documented in `docs/business.md`, `docs/business-access.md`, `docs/business-broker.md`, `docs/business-ui.md`.
- Architecture for the second version: accounts and sign-in, the configuration page and its administration API, transport and TLS, and the container image, each in its own sub-document (`docs/architecture-accounts.md`, `docs/architecture-config-page.md`, `docs/architecture-transport.md`, `docs/architecture-container.md`), with the security, quality and broker documents updated and the decisions ADR-041 to ADR-062.
- Broker code for the second version: accounts and sign-in with the four roles, the configuration page at `/config` with its JSON API under `/api/v1/admin`, the initial administrator `admin` created at start-up, and the command-line commands `admin user list|role|enable|disable|set-password`.
- HTTPS served by the broker with a certificate and key (TLS 1.3 only, HSTS, 30-second header timeout); the session cookie is always `Secure`.
- Container image: `Dockerfile` (distroless non-root runtime) and a CI job that publishes it to the GitHub Container Registry on `v*` tags.
- Quality: feature coverage 45/45, line coverage 98.1% (Rust) and 92.9% (Java).

### Changed
- Web data pages need a sign-in with a role of `reader` or higher; plain HTTP is served only on a loopback address.
- README reduced to what the project is, installation, usage with examples, documentation and licence; usage details, known limitations and latest changes moved to [usage details](usage.md).

### Removed
- The `CONTRACTBROKER_SECURE_COOKIES` setting: the session cookie is always `Secure`.

## 0.0.1 — 2026-11-26 00:51 +0000
### Added
- Business requirements REQ-001 to REQ-032 (all implemented) in `docs/business.md` and its sub-documents: broker, Maven plugin, verification.
- Architecture written for the first version (`docs/architecture.md` and its sub-documents: broker, Maven plugin, security, quality and dependencies), with the design and the main decisions.
- Code: the broker in Rust (REST API, read-only web page, PostgreSQL storage, team tokens, administration command) and the Maven plugin in Java (`contract-annotations`, `contract-core`, `contract-broker-client`, `contract-analysis`, `contract-maven-plugin`); feature coverage 32/32, line coverage 98.2% (Rust) and 92.9% (Java).
- README and roadmap written for the first version.

### Changed
- README installation says that nothing is released or published yet and describes the build from source (`cargo build --release`, `mvn -f java/pom.xml install`); usage commands, settings, Maven coordinates, goals and environment variables were checked against the code.

### Workflow
- Quality gates, versioning, CI and release artefacts extended to the Java part.
