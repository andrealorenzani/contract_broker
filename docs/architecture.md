# Architecture

The contract broker has two parts that talk only through the broker's REST API:

1. **Broker** (Rust, repository root): a web service backed by a database (PostgreSQL in 0.1.0 and 0.2.0; six engines and a memory store from 0.3.0). It stores endpoint definitions (OpenAPI), client definitions (outgoing calls), external Swagger files, deployments per environment and verification results. It answers reads without a token and checks a team token on every write. From 0.1.0 it also has user accounts with four roles, a configuration page, HTTPS served by itself on every address, never without a certificate (from 0.6.1; plain HTTP only on `127.0.0.1`, opt-in) and a container image.
2. **Maven plugin** (Java 17 bytecode, `java/`): added to a Spring Boot 3.x project. After the build it reads the compiled classes and publishes the project's endpoints and calls. At test time it compares the project with the definitions of its counterparts and fails the build on a broken contract.

Nothing runs the application: both sides work on definitions and bytecode (static analysis). From 2.0.1 a Flutter library and command line read the Dart code of an app in the same way, and the app's connections are checked against the services it calls ([Flutter apps](architecture-mobile.md)).

The modules of the broker and of the plugins, their dependencies, the storage layout and the path of a request are in [code architecture](code-architecture.md), checked against the code at 1.2.2.

## Component map

```mermaid
flowchart LR
  subgraph Project[Spring Boot project build]
    C[compiled classes + classpath] --> P1[publish goal, after package]
    C --> P2[verify goal, at test phase]
  end
  P1 -- "PUT endpoints, clients (team token)" --> B
  P2 -- "GET consumers, endpoints, external Swagger (no token)" --> B
  P2 -- "POST verification results (team token)" --> B
  Pipeline[CI pipeline] -- "PUT deployment (team token)" --> B
  Browser[Browser] -- "sign in, configuration page (session)" --> B
  Browser -- "read pages (reader or higher)" --> B
  Browser -- "import of a definition file (any writer or administrator, session, 1.2.0)" --> B
  Operator[Operator, shell] -- "admin and config commands" --> DB
  Desktop[Double click: launcher, loopback HTTPS with a local certificate] --> B
  Assistant[MCP client] -- "/mcp (team token in header)" --> B
  Down[Service that goes down] -- "POST outage (team token)" --> B
  Gradle[Gradle project build, 1.0.1] -- "publish and verify (team token, no token for reads)" --> B
  B[Broker: HTTPS with every route, plus an optional plain HTTP listener on 127.0.0.1 only (0.6.1); axum API, pages, sessions, MCP] --> DB[(PostgreSQL, MySQL, SQLite, Cassandra, DynamoDB, Redis or memory; optional from 0.2.0)]
```

## Sub-documents

- [Broker](architecture-broker.md): components, data model, REST API, web pages, administration.
- [Accounts and sign-in](architecture-accounts.md) (0.1.0): users, roles, passwords, sessions, the first administrator.
- [Configuration page and administration API](architecture-config-page.md) (0.1.0): pages, JSON API, rights, settings.
- [Transport and TLS](architecture-transport.md) (0.1.0; 0.6.1 rule in [listeners](architecture-listeners.md)): HTTPS with a certificate and key, the plain listener on `127.0.0.1` only (0.6.1), cookie flags, start-up checks; the launcher's HTTPS with a local certificate (0.2.0).
- [Certificate command](architecture-certificate.md) (0.6.1; 1.0.1: configuration-page certificate form, renewal with the same key, reload, key-file rules on Windows and in containers).
- [Container image](architecture-container.md) (0.1.0): Dockerfile, mounted certificate, publication to the GitHub Container Registry.
- [Maven plugin](architecture-plugin.md): modules, bytecode analysis, publication and verification flow (1.0.1: shared runner, several trust files).
- [Gradle plugin and Kotlin](architecture-build-tools.md) (1.0.1): the Gradle plugin with its publish and verify tasks, the runner module, the marker artefact, Kotlin from compiled classes.
- [API versions and republication](architecture-versions.md) (1.0.1): the API version inferred from the path, the digest rule for a publication that is sent again.
- [Start, database set-up and settings](architecture-start.md) (0.2.0): double click starts the interface in the browser, the database set-up, the settings file, the no-database state.
- [Aliases, interaction map and faulty services](architecture-map.md) (0.2.0; 1.0.1: outage over MCP): `@ContractServiceName`, the map, faults, notifications, the MCP endpoint.
- [Example and Maven Central](architecture-distribution.md) (0.2.0): the example folder, the Central Portal publication and the owner's set-up.
- [Database engines](architecture-storage.md) (0.3.0): six database engines and the memory store, creation of a missing database, TLS and secrets, the key-value layout, the memory rule and the decided questions (AWS credentials, memory on a shared server).
- [Outages and severity](architecture-outage.md) (0.3.0): the outage endpoint, the affected-components answer, the severity of calls, the client field.
- [Audit history](architecture-history.md) (0.3.0): declared outages and broken contracts, paging, limits.
- [Teams, ownership and registration](architecture-teams.md) (0.4.0): owner instead of grants, registration route, migration.
- [Team removal, reassignment and owner checks](architecture-removal.md) (0.4.0; REQ-081, REQ-082): what a removal deletes, the reassignment, the atomic owner check per engine, the broken-contract archive.
- [Interface menu, pages and filters](architecture-ui.md) (0.4.0): Teams, Map and API pages, Configuration sections, account page.
- [Listeners](architecture-listeners.md) (0.4.0; 0.6.1 rule): HTTPS main listener on every address, optional plain listener on `127.0.0.1` only, the peer rule by connection (0.6.1 replaces the 0.4.0 allow-list).
- [Libraries](architecture-libraries.md) (0.5.0, built): Apache Camel 4 routes and REST DSL, Apache HttpClient 5 and Retrofit calls, bytecode models and their limits.
- [Local use](architecture-localhost.md) (0.6.1): HTTPS on `localhost`, plain HTTP on `127.0.0.1` only, the command's certificate, the plugin's CA file.
- [Standalone Camel and XML routes](architecture-camel.md) (0.6.0; 1.0.1: YAML routes, Camel 3 standalone, camel-ahc): which projects the plugin accepts, Camel 4 without Spring Boot, Camel XML route files and their provider link.
- [Splash screen](architecture-splash.md) (0.6.0): the splash on every page once per browser per version, the picture and the changes embedded at build time; 2.0.1: README picture.
- [Community documents and project page](architecture-page.md) (0.6.0): the GitHub community files, the static project page in `github_page/`, its pictures and the Pages workflow.
- [Service page and verification runs](architecture-service-page.md) (1.2.0): the test badge, the five-run section, the runs page, the expandable sections, the reference buttons.
- [Retention](architecture-retention.md) (1.2.0): the latest-run summary, the retention settings and pass, the audit history it deletes.
- [Paging](architecture-paging.md) (1.2.0): the `page` and `size` parameters of the REST lists, the total header, the configuration lists.
- [External APIs in bulk](architecture-external.md) (1.2.0): undeclared providers listed in the build, the folder of definitions, the browser import.
- [Flutter apps](architecture-mobile.md) (2.0.1): the Dart annotation package (BSD-3-Clause), the command line that reads the Dart code, the Gradle plugin for Android, apps as services with clients only.
- [Contract rules and EXPECTED data](architecture-verification.md) (2.1.0): the WARNING for a provider with no definition, mandatory and optional data, the `@ContractExpected` marker and the standard not-null annotations.
- [Navigation](architecture-navigation.md) (2.1.0): the team tree, the API table with its changed time, the endpoint list with the callers, the stored digest of each API.

- [Security](architecture-security.md): threat model, controls, secrets, input validation, supply chain.
- [Quality and dependencies](architecture-quality.md): non-functional targets, testing, CI, crates and licences.
- [Hardening](architecture-hardening.md) (0.4.1; 1.0.1: sign-in limit per address, trusted proxies, set-up token): login and registration limits, database TLS rule, audit of configuration changes, certificate reload and expiry, health route and container check, pinned images, supply-chain gate, plugin relocation and CA file, browser and measurement checks; measured results in [measures](architecture-measures.md).

## Main technical decisions

- Broker in Rust with axum, tokio and sqlx (PostgreSQL); the plugin in Java with ASM for bytecode, Jackson for JSON and the JDK HTTP client.
- Static analysis reads `.class` bytes from `target/classes` and the compile classpath. No class is loaded, so no static initialiser of the analysed project runs.
- External API files may be Swagger 2.0 or OpenAPI 3.0/3.1, JSON or YAML: the plugin converts them to OpenAPI 3.x before the upload, so the broker stores one format (the conversion may change types or names; users are told). From 1.2.0 the browser import converts Swagger 2.0 in the broker with the same rules (ADR-236).
- The broker resolves counterpart versions (deployed in the environment, else latest published), so the plugin receives one answer per counterpart.
- Team tokens are random 256-bit values shown once; the broker stores only their SHA-256 hash; one active token per team (ADR-036).
- External API files declared in the POM win at verification time over the file stored in the broker, with no fallback when the declared file is unusable (ADR-034).
- From 0.1.0: accounts with the roles `untrusted`, `reader`, `writer` and `admin`; Argon2id passwords; server-side sessions in a `SameSite=Strict` cookie; CSRF checks on every session write; the rights are decided in one pure function (ADR-041 to ADR-047).
- Administration: the command line on the broker host (kept) and, from 0.1.0, the session-protected administration API that the configuration page calls (ADR-046).
- Transport (0.1.0): with a certificate and key the broker serves HTTPS itself, TLS 1.3 only, HTTP/1.1; without them it does not start (from 0.6.1; plain HTTP only on `127.0.0.1`, see [listeners](architecture-listeners.md)); the session cookie is always `Secure` (ADR-059 to ADR-062). The launcher (0.2.0) serves HTTPS with a local certificate on loopback (ADR-082, ADR-083).
- Container image: distroless non-root runtime, configuration by environment only, certificate and key mounted at run time, port 8443, published to the GitHub Container Registry at each version tag (ADR-054, ADR-055, ADR-061).
- Strict defaults: every check is `fail` unless a mode is lowered in the POM.
- 0.2.0: one executable; without a command it is a launcher that serves the interface on loopback over HTTPS (local certificate) and opens the browser; the database may be absent (the broker then answers 503 on API and MCP); the start-up settings live in a TOML settings file that environment variables override (ADR-064 to ADR-073, ADR-082 to ADR-085); anonymous visitors see only whether a database is connected (ADR-085).
- 0.2.0: a service alias from `@ContractServiceName` lets `@ContractProvider` name it; the map and the faulty-service notifications are computed from the published client definitions; MCP is stateless over `rmcp` (ADR-074 to ADR-079).
- 0.2.0: Maven artefacts go to Maven Central through the Sonatype Central Portal, only from a release tag (ADR-080, ADR-081).
- 0.3.0: six database engines (PostgreSQL, MySQL, SQLite, Cassandra, DynamoDB, Redis) and the memory store behind the same store traits; a missing database is created; SQL engines keep their constraints, key-value engines use reservations and one pointer write per visible change in 0.3.0, and one atomic transaction per change from 0.4.0 (ADR-086 to ADR-094, ADR-117). Client calls carry a severity; the outage endpoint answers the affected components; the history keeps declarations and broken contracts (ADR-095 to ADR-097).

- 0.4.0: team ownership replaces grants, the registration route claims a service for a token team, the token listener serves token calls over plain HTTP, the peer rule decides the routes of plain connections, the interface gets Teams, Map filters, an API page, a five-section Configuration page and an account page (ADR-100 to ADR-112). Removing a team deletes its services; an administrator reassigns a service; every write checks the owner in its own atomic step; the broken-contract history of a removed team is archived (ADR-113 to ADR-120; [removal](architecture-removal.md)).

- 0.5.0 (built): Camel 4 and two more HTTP libraries as bytecode models of the same analysis, no runtime dependency added; localhost over HTTP and HTTPS with the operator's certificate and the plugin's CA file, no broker behaviour change.

- 0.6.0: standalone Camel 4 and Camel XML routes read by the plugin with the same analysis and a hardened XML parser; a splash screen embedded in the broker, once per browser per version; community files and a static project page with a Pages workflow; no runtime dependency added.

- 0.6.1: every connection that leaves the machine is HTTPS; plain HTTP only on `127.0.0.1` (opt-in); the broker starts only with a certificate and key, which `contract_broker certificate` makes; one broker-URL rule for the plugin and the decorations (ADR-169 to ADR-179; [listeners](architecture-listeners.md), [certificate](architecture-certificate.md)).

- 1.0.1 (ADR-182 to ADR-201): certificates from the configuration page (form, renewal with the same authority key, reload); key-file rules for Windows and containers; set-up token kept out of arguments and URLs; administrators never locked by the account rule, a per-address sign-in limit, trusted proxies; API versions read from the path; a repeated publication writes only a change; Camel YAML, Camel 3 standalone and camel-ahc in the plugin; a Gradle plugin (Groovy and Kotlin scripts) on a shared runner module; outage declared over MCP. No new runtime dependency in the broker except `windows-sys` on Windows; Java adds the Gradle API (compile-only) and `kotlinx-metadata-jvm`.

- 1.1.0 (ADR-202 to ADR-220): the interface redesign (side menus per entry, one page per configuration area, Swagger-style OpenAPI reference rendered by the broker, service page with fault details and icon-marked verification results, light and dark themes); fault severity and description stored with the fault; security gate with yanked crates and one TLS provider; examples over HTTPS; engine feature flags; aggregate Java coverage.

- 1.2.0 (ADR-221 to ADR-237): the service page with a test badge from the latest run per consumer and provider, native expandable sections and a runs page; retention of verification runs and of the audit history, off by default and set on its own configuration area; paged REST lists and configuration lists (total in a header); undeclared providers listed in the build, a folder of definitions; a browser import (any writer or administrator) that makes an uploaded Swagger 2.0 or OpenAPI file the service's definition of the chosen version, Swagger 2.0 converted by the broker with the plugin's rules (ADR-236); one new runtime crate, a YAML parser for the import (ADR-237).

- 2.1.0 (ADR-261 to ADR-273; planned): a consumer whose provider has no definition gets a WARNING; optional data may be omitted, mandatory data must be sent; EXPECTED data is flagged on both sides; the certificate file carries the whole chain, the form takes more fields and a certificate may be uploaded; the team tree, the API table and the endpoint list replace the team page and the API filters; every contract plugin (Maven, Gradle, Flutter Gradle) is off unless enabled by one parameter, the same name in each; the local stack and the guides are added. No new crate and no new Java dependency.

Each sub-document gives its decisions with the alternatives considered and the reason for the choice.
