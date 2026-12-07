# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 0.6.1 — 2026-12-06 21:20 +0000
### Release 0.6.1 — Broker and plugin for Maven Camel and Spring
Highlights since the previous release (0.6.0 and 0.6.1):
- Maven plugin: Apache Camel 4 projects without Spring Boot and Camel routes written in XML are analysed; a Spring Boot 3 project with Camel 3 stops the build with a clear message.
- Encrypted remote access: the broker serves HTTPS on every address that is not loopback; the `contract_broker certificate` command makes the certificate authority and the server certificate; the broker warns when its certificate expires within 30 days.
- The Maven plugin requires an `https://` broker URL, except a plain `http://` URL to `127.0.0.1`.
- Splash screen per version, shown once per browser; community documents on GitHub; project page with a Security section.
- Rust library updates (rcgen, redis, rustls, serde_json, sha2); the test suite runs faster.
- Breaking, read before upgrading (`docs/usage-upgrade.md`): the broker does not start without a certificate and key pair, and does not serve remote plain HTTP; a plain `http://` broker URL other than `127.0.0.1` stops the Maven build; clients that trust the broker take the `ca.crt` file of `contract_broker certificate`; a certificate that has expired stops the start, and `certificate --force` renews it (when the authority has expired, every client takes the new `ca.crt`).

### Added
- `contract_broker certificate` command: it makes a certificate authority (`ca.crt`, the file clients trust) and a server certificate signed by it for the broker's HTTPS listener, four files in all (`ca.crt`, `ca.key`, `broker.crt`, `broker.key`), keys readable by their owner only; `--force` renews the pair and keeps the authority while it is valid (REQ-146, `docs/usage-broker.md#the-certificate-command`).
- The broker reports at start-up a server certificate that expires within 30 days, and stops when it has expired, naming the renewal command (`docs/usage-broker.md#https-and-certificates`).
- Project page: a Security section that states the encryption rules, the local certificate and the accepted risks (REQ-138, `docs/business-page.md`).
- Requirements REQ-145 to REQ-148 built: every connection that leaves the machine is encrypted with HTTPS; the README and the usage documents give the complete HTTPS start steps (`docs/business-broker.md`, `docs/business-access.md`, `docs/usage.md`).
- Architecture documents: `docs/architecture-certificate.md`; `docs/architecture-listeners.md`, `docs/architecture-transport.md` and `docs/architecture-localhost.md` describe HTTPS on every address that is not loopback and plain HTTP on `127.0.0.1` only.

### Changed
- Remote access is HTTPS only (REQ-015, REQ-041, REQ-043 to REQ-045, REQ-123, REQ-138): the broker serves HTTPS on every address that is not loopback, and plain HTTP is kept only on `127.0.0.1` for local tools (`--http-listen`, `docs/usage-broker.md#plain-http`).
- The Maven plugin requires an `https://` broker URL, except a plain `http://` URL to `127.0.0.1`; the property `contractbroker.allowInsecureHttp` has no effect any more and the build warns when it is set (REQ-015, `docs/usage-plugin.md#https-and-the-ca-file`).
- Breaking: the broker does not start without a certificate and key pair (REQ-147); a plain `http://` broker URL other than `127.0.0.1` stops the build; clients that trust the broker take the `ca.crt` file of the certificate command; setups that reach the broker over plain HTTP from another machine must move to HTTPS (`docs/usage-upgrade.md`).
- Roadmap: certificate form on the configuration page, trusted certificates and mutual TLS for pipelines are listed as future work.

## 0.6.0 — 2026-12-06 18:52 +0000
### Added
- Apache Camel 4 projects without Spring Boot and Camel routes written in XML are analysed by the Maven plugin (REQ-124 to REQ-144, built; `docs/business-camel.md`).
- A splash screen per broker version, shown once per browser in the broker and on the configuration page (`docs/business-splash.md`).
- Community documents on GitHub: code of conduct, contributing guide, security policy, support and issue forms (`docs/business-community.md`).
- A project page in `github_page/` with introduction, topic sections, timeline, downloads, libraries and footer, with transparent PNG pictures (`docs/business-page.md`).
- Architecture for the standalone Camel 4, Camel XML routes, splash screen and project page, now built: Camel 4 projects without Spring Boot and Camel XML route files read with a hardened XML parser (`docs/architecture-camel.md`); a splash screen embedded in the broker, shown once per browser (`docs/architecture-splash.md`); the community files and the project page with its pictures and the Pages workflow (`docs/architecture-page.md`); the overview in `docs/architecture.md`.

### Changed
- Maven plugin: a Spring Boot 3 project with Camel 3 on the classpath now stops the build with a clear message.
- Documentation: the business requirements for 0.6.0 are split into `docs/business-community.md`, `docs/business-camel.md`, `docs/business-splash.md` and `docs/business-page.md`, indexed from `docs/business.md`.
- Roadmap: the Camel XML DSL item is removed (delivered in 0.6.0); Camel YAML DSL, Camel 3, other Camel components and the JDK and Jersey clients stay in the roadmap; the owner settings (GitHub Pages, private vulnerability reporting) are listed; the 0.6.0 architecture markers of the architecture documents are set to built, and the Camel library line is updated.

## 0.5.0 — 2026-12-06 10:13 +0000
### Added
- Business requirements for the Apache Camel, HTTP library and usage version (REQ-116 to REQ-123): the plugin analyses Apache Camel 4 Java DSL projects on Spring Boot 3.x or later (`camel-http` calls, REST DSL endpoints and `@ContractProvider` decoration), Apache HttpClient 5 classic API and Retrofit calls, an example of Camel producer and consumer, and a README of short usage steps with linked usage documents, working over HTTP and HTTPS on localhost (`docs/business-camel.md`, `docs/business-usage.md`).
- Architecture for the Camel, HTTP library and usage version (built): Camel 4 Java DSL routes and REST DSL endpoints analysed with the starter, Apache HttpClient 5 and Retrofit call models, HTTP and HTTPS on `localhost` with the plugin's `caCertificate` (`docs/architecture-libraries.md`, `docs/architecture-localhost.md`, decisions ADR-140 to ADR-149 in `ai-docs/architecture.md`).
- Roadmap: the postponed items of the version are listed (JDK and Jersey clients, Camel XML and YAML DSL, other Camel components, HttpClient async API and HttpClient 4, response fields of HttpClient 5 and Camel calls, README steps check).

- Code (built): Apache Camel 4 Java DSL routes and REST DSL endpoints, Apache HttpClient 5 classic calls and Retrofit calls are analysed by the Maven plugin (REQ-116 to REQ-121); the Camel producer and consumer example (`example/camel-producer`, `example/camel-consumer`, REQ-122); HTTP and HTTPS on `localhost`, with the broker serving HTTPS on loopback and the plugin trusting the local certificate through `caCertificate` (REQ-123).

### Changed
- README: a contents list, a short description of the project, the installation and seven usage steps that run a local broker over plain HTTP on `127.0.0.1`; the details moved to the usage documents (`docs/usage.md` and `docs/usage-*.md`) and the Camel example to `example/README.md`. The installation states that no GitHub Release is published yet.

### Quality
- Rust line coverage 96.5%, Java line coverage 92.9%, feature coverage 119 of 119 implemented requirements with a test.

## 0.4.2 — 2026-12-06 09:46 +0000
### Fixed
- Continuous integration: the `advisories` job builds a CycloneDX list of the resolved Maven dependencies (cyclonedx-maven-plugin 2.9.1, test and provided scopes excluded) and osv-scanner scans that list. Before, osv-scanner could not resolve the sibling Maven modules from the pom files and checked nothing.

### Security
- Maven: guava is pinned to 33.7.2-android in the dependency management of `java/pom.xml`, which fixes GHSA-xxph-c9ww-hj94 (guava 32.1.3-android, pulled in by swagger-core through swagger-parser-v2-converter), the advisory the scan now reports.

## 0.4.1 — 2026-12-06 02:02 +0000
### Added
- Business requirements for the hardening version (REQ-083 to REQ-115; REQ-088, REQ-089, REQ-091 and REQ-108 are planned and not built): stronger sign-in limits and password entry without the screen, TLS for every remote database connection, a health route and a container health check, paged reads of the Cassandra and DynamoDB stores, a pinned base image, a shared PostgreSQL between broker instances, Spring Boot 4 and Jackson 3 projects in the plugin, an internal certificate authority file for the plugin, and more checks in continuous integration (`docs/business-hardening.md`).
- Business: the items that need an owner decision, an outside account, another system or new scope are listed in `docs/business-later.md`; they stay in the roadmap.
- Architecture: the hardening design (ADR-121 to ADR-139; `docs/architecture-hardening.md`): login and registration limits, database TLS rule, audit of configuration changes, certificate reload and expiry, health route and container check, pinned images, supply-chain gate, plugin relocation and CA file, and the quality measures (`docs/architecture-measures.md`, measured results recorded).
- Code for the hardening version (implemented: REQ-083 to REQ-087, REQ-090, REQ-092 to REQ-107 and REQ-109 to REQ-115): the sign-in lock and the registration limit, the database TLS rule for Cassandra nodes and its opt-out warning, the start-up sweep of failed publications, the audit of configuration changes, the certificate reload on the configuration page and the expiry warning, the accepted host names setting, the health route, the `contract_broker health` command and the container health check, the set-up failure reason, paged Cassandra and DynamoDB reads, the pinned base image, two instances on one PostgreSQL, Spring Boot 4 and Jackson 3 projects in the plugin, the relocated plugin libraries and the `caCertificate` option, logs without colour codes in files, and the CI, test and measurement scripts (`scripts/measure.sh`, `scripts/concurrency.sh`).

### Changed
- Business: REQ-015 names the `externalSwaggers` setting of the plugin (`docs/business-plugin.md`).
- `admin user set-password` reads the password without showing it, and the health route of the broker is served without sign-in.

### Security
- Sign-in: after 5 failed attempts within 10 minutes an account is refused for 15 minutes (the refusal looks like a wrong password).
- Registration: at most 10 attempts per client address per hour; the 409 answer for a taken name is unchanged.
- Database connections, including Cassandra nodes found from a contact point, follow the TLS rule unless the operator opts out, and the opt-out writes a warning at start-up.
- Plain HTTP and the launcher accept only the listener's Host name by default; the accepted host names are set on the configuration page.
- Certificates: a failed reload keeps the current certificate; a warning at start-up within 30 days of expiry, an error after it.

### Quality
- Feature coverage 111/111; line coverage 96.5% (Rust) and 93.0% (Java). REQ-106, REQ-107 and REQ-109 are verified only from the workflow text and local stand-ins, not yet by a run on GitHub.

## 0.4.0 — 2026-12-05 23:45 +0000
### Added
- Business requirements for the fifth version (REQ-072 to REQ-082, implemented): services are registered by the team's write token on the first verify or publish, with no service grants, and team removal and service reassignment by an administrator (REQ-081, REQ-082) (`docs/business-broker.md`); a Teams menu, a map wrapped per team with filters, an API page with filters, a Configuration menu with five full-width sections and an account page (`docs/business-ui.md`, `docs/business-map.md`); example and README commands that run the checks as written (`docs/business-distribution.md`).
- Architecture: teams and ownership, the registration route `PUT /api/v1/services/{service}/registration`, the team pages and the endpoint listing, the configuration sections and the account page, and the plain-HTTP listener rules (ADR-100 to ADR-120; `docs/architecture-teams.md`, `docs/architecture-ui.md`, `docs/architecture-listeners.md`, `docs/architecture-removal.md`), built.
- Code for the fifth version (REQ-072 to REQ-082, implemented): the registration route and the first-use registration of the plugin, team removal with the archive of broken contracts, the reassignment of a service, the Teams, Map, API, History and Configuration pages and the account page, the endpoint listing, the plain-HTTP token listener (`--http-listen`, `CONTRACTBROKER_HTTP_LISTEN`) with the peer rule, and the commands `admin user add`, `admin team remove` and `admin service assign`.

### Changed
- Business: only writes need a team write token; reads stay open, also over plain HTTP. HTTPS for the interface and sign-in, and write tokens accepted over plain HTTP too (`docs/business-access.md`, `docs/business-start.md`). The configuration page sets the running settings: body limit, pool size and request timeout (REQ-051).
- Architecture: a token writes only the services its team owns; service grants are removed. Migration from grants to ownership: each service goes to the team with the lowest id among the teams granted to it on SQL databases, and to the team with the first name in byte order on key-value databases (ADR-119); a service with no grant stays unowned until a team registers it. Removing a team deletes its services (ADR-102, ADR-104, ADR-105, ADR-113).
- Architecture: without a certificate and key the broker serves plain HTTP on any address, not only on loopback; the plugin registers each service on its first verify or publish and no longer refuses `http://` (ADR-100, ADR-112).
- Quality: feature coverage 82/82, line coverage 96.4% (Rust) and 92.9% (Java).
- Upgrade from 0.3.0: service grants become ownership on the first start (lowest team id on SQL, first team name on key-value engines); a plugin of 0.3.0 cannot write a new or an unowned service; Cassandra records move to one partition `core` on the first open (stop the older broker first); DynamoDB needs `dynamodb:ConditionCheckItem`; without a certificate the broker serves plain HTTP on any address (`docs/usage.md`, "Upgrading to 0.4.0").
- Departures from the plan, as built (each is in the architecture documents, decision numbers in brackets):
  - the early owner check stays in `auth` as a fast refusal, and the store checks the owner again inside each write (ADR-115);
  - on key-value engines the owner lives only in `meta/names`; the copy in `services/<name>` and its start-up repair were not built (ADR-117);
  - the broken-contract cursor is the run id, not (time, run id) (ADR-116);
  - the owner migrations are `0005_owners` (PostgreSQL) and `0002_owners` (MySQL, SQLite), not `0004` (`docs/architecture-broker.md`);
  - the team revoke command is removed; a token is revoked with `admin token revoke` (ADR-119);
  - the Teams menu reads the list from `GET /api/v1/teams`, the History menu is kept, and the map stays at `/map` with faults marked in its side panel (`docs/architecture-ui.md`, `docs/business-ui.md`, `docs/business-map.md`);
  - the memory engine is refused also when the token listener is not on loopback (ADR-119);
  - a remote plain HTTP address refuses the set-up and administration routes too, through an allow-list of routes that amends the peer rule (ADR-118, ADR-101);
  - the container uses plain HTTP only with empty TLS variables, and never generates a certificate (ADR-119);
  - the plugin no longer refuses `http://`; `contractbroker.allowInsecureHttp` is ignored (ADR-112);
  - a crash can leave documents that no sweep removes at start-up, so the sweep is still open (ADR-099, roadmap).

### Security
- Business: calls over plain HTTP are not encrypted; the risk is accepted for 0.4.0 and listed in the roadmap (`docs/business.md`).
- Architecture: on a plain listener, a non-loopback peer gets only team-token calls and reads; sign-in, passwords, session cookies and the web pages stay on loopback (ADR-101).
- Architecture: team tokens travel in clear over plain HTTP when no certificate is set, and no option encrypts them; the risk is listed in the roadmap (ADR-100, `docs/architecture-security.md`).

### Removed
- Service grants: the `admin team grant` and `admin team revoke` commands, the grant routes `PUT` and `DELETE /api/v1/admin/teams/{team}/services/{service}`, and the grant table `team_services` (ADR-102).
- The loopback-only rule for plain HTTP (ADR-060, replaced by ADR-100 and ADR-101), and the plugin's refusal of `http://`.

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
