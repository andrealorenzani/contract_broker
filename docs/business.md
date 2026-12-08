# Business

The contract broker keeps the API contracts of Spring Boot services in one place and tells teams, at build time, when a change in one service would break another service that calls it or that it calls.

Sub-documents:
- [Broker](business-broker.md): the shared store, its REST API, its web page, its security.
- [Maven plugin](business-plugin.md): what the plugin publishes after the build and how it finds the calls.
- [Verification](business-verification.md): the checks at test time, the breaking-change rules, the modes.
- [Accounts and roles](business-access.md): registration, the four roles, the initial administrator (0.1.0).
- [Configuration page](business-ui.md): the browser page that configures the broker (0.1.0).
- [Start and administration](business-start.md): double-click start, database set-up, running with no database, command-line parity (0.2.0).
- [Interaction map and faulty services](business-map.md): service aliases, the map of calls, faulty services with notifications, API and MCP (0.2.0).
- [Example and Maven Central](business-distribution.md): the example producer and consumer, publication of the Java artefacts at release (0.2.0).
- [Database engines](business-storage.md): six database engines and an in-memory store, database created when missing, TLS for a remote database (0.3.0).
- [Audit history](business-history.md): declared outages and broken contracts kept in histories (0.3.0).
- [Hardening and quality](business-hardening.md): security, robustness, CI and quality items of 0.4.1 (some built later, see the file).
- [Apache Camel and more HTTP libraries](business-camel.md): Camel 4 routes, Apache HttpClient 5 and Retrofit calls, a Camel example (0.5.0); standalone Camel and XML routes (0.6.0).
- [Usage documents and local use](business-usage.md): the README steps, the usage documents, HTTP and HTTPS on localhost (0.5.0).
- [Community documents](business-community.md): code of conduct, contributing guide, security policy, support, issue and pull request forms (0.6.0).
- [Splash screen](business-splash.md): the version splash of the broker's pages and of the configuration page (0.6.0).
- [Project page](business-page.md): the GitHub project page with its sections, timeline, downloads and libraries (0.6.0).
- [Left for later](business-later.md): roadmap items not in 0.4.1, with the reason (owner decision, external account, other systems, new scope).
- [Certificates and sign-in](business-certificates.md): certificate form and renewal, several authority files for the plugin, sign-in lock, trusted proxies (1.0.1).
- [API versions and re-submission](business-versions.md): API version read from the path, repeated publication of a version (1.0.1).
- [Gradle and Kotlin](business-build-tools.md): Spring Boot projects built with Gradle and written in Kotlin (1.0.1).

## Purpose and problems solved

- A provider changes an endpoint and breaks a consumer that nobody told.
- A consumer calls an endpoint with wrong parameters, or reads response fields that no longer exist.
- Nobody has a single view of who calls whom and which version runs in which environment.

## Parts

1. **Broker** (Rust, repository root): stores endpoint definitions (OpenAPI/Swagger), client definitions, versions deployed per environment, and verification results in the database the operator chooses (REQ-062). Exposes a REST API, a read-only web page and, from 0.1.0, a configuration page. It is also packaged as a container image (0.1.0).
2. **Maven plugin** (Java, `java/`): after the build, analyses the built project and publishes its outgoing calls and its exposed endpoints to the broker. At test time it checks both directions against the broker.

## Users

- **Backend developers** of Spring Boot services: see contract breaks in their own build, before merging.
- **Team leads and release managers**: see who calls whom, what runs where, and the verification history.
- **CI pipeline operators**: configure the broker URL, their team's write token and the environment of each build.
- **Broker administrators**: sign in to the configuration page to manage users, roles, teams, write tokens and the settings (0.1.0; 0.4.0 without service grants).
- **Registered users** (untrusted until promoted): an account that sees nothing until an administrator gives it a role (0.1.0).
- **Owners of external APIs** (outside the organisation): their Swagger file can be attached by a team, so calls to them are checked too.
- **Operators on a workstation or in a small team** (0.2.0): start the broker by double-click and configure it without a terminal.
- **Incident responders** (0.2.0): see which services depend on a failing service, and mark it faulty, on the map, by API or by a tool that speaks MCP.
- **Apache Camel teams and teams using Apache HttpClient 5 or Retrofit** (0.5.0): the same build-time contract checks as Spring Boot services with REST calls.
- **New users of the README** (0.5.0): they start the database, the broker, the team and the plugin by following short steps, each with its details in `docs/`.
- **Standalone Camel teams and teams with Camel XML routes** (0.6.0): the same build-time contract checks without Spring Boot, and for routes written in XML.
- **Visitors of the GitHub project page and contributors** (0.6.0): they read what the project is, download it, and find how to report a problem or send a change.

## Scope of 0.0.1

Everything below is implemented in 0.0.1. Requirements are in the sub-documents, each marked implemented.

- Broker storage, REST API, read-only web page, per-team token writes (REQ-001 to REQ-009, REQ-030, REQ-031).
- Plugin publication of client and endpoint definitions, static OpenAPI generation, discovery of calls in six libraries and their configuration (REQ-010 to REQ-017, REQ-032).
- Strict contract checks in both directions, environment-based counterpart versions, configurable modes (REQ-018 to REQ-028).
- Quality gates of the Java side (REQ-029).

## Scope of 0.1.0

- Configuration page: every runtime setting of the broker is changed in a browser page of the broker (REQ-039, REQ-040).
- Accounts and four roles (`untrusted`, `reader`, `writer`, `admin`); registration; the initial administrator `admin`, who must change its password at first sign-in (REQ-033 to REQ-038).
- HTTPS served by the broker itself, and no credential sent in clear (REQ-043 to REQ-045). The REST API stays open to reads, over HTTPS from any machine and over loopback plain HTTP on `127.0.0.1` when the operator has switched it on (REQ-044); only the web page needs a signed-in account, see [accounts and roles](business-access.md).
- Container image: a Dockerfile, published to the GitHub Container Registry at each version tag (REQ-041, REQ-042).
- README reduced to What the project is, Installation, Usage (with a code example), Documentation and License. The rest moves to a document in `docs/`, linked from Documentation (documentation item, not a requirement).

## Scope of 0.2.0

- Double-click start: the executable opens the broker's user interface, which sets the database and every other setting, and shows the database to signed-in users; anonymous visitors see only whether a database is connected (REQ-046 to REQ-048, REQ-051, REQ-052).
- The broker runs with no database: it warns, and every API and MCP call returns an error message (REQ-049).
- Every administration action of the interface is also a command-line command (REQ-050).
- Service aliases: `@ContractServiceName` names a service and `@ContractProvider` may use that name (REQ-053, REQ-054).
- Interaction map on the broker page, faulty services with red and yellow notifications, through the page, the REST API and MCP (REQ-055 to REQ-059).
- Example producer and consumer in `example/` (REQ-061); Java artefacts published to Maven Central only at a release (REQ-060).

## Scope of 0.3.0

- Six database engines (MySQL, PostgreSQL, Cassandra, DynamoDB, Redis, SQLite) and an in-memory store; the database is used if it exists and created if it does not (REQ-062 to REQ-064).
- TLS for a database address on another machine, with an explicit opt-out (REQ-071).
- An endpoint for a service that goes down: it answers with the affected services, their severity and the affected endpoints; `@ContractProvider` gets a severity (REQ-065 to REQ-068).
- An audit history of declared outages and of broken contracts (REQ-069, REQ-070).

## Scope of 0.4.0

- Simpler publishing: a team's token writes only its team's services, a service is registered to the team of the token only by the registration call that the plugin makes first in verify and publish; any other write to an unknown service is refused; no service grants (REQ-030, REQ-031, REQ-072). Removing a team removes its services, and an administrator can assign a service to another team (REQ-081, REQ-082).
- Teams menu, a map wrapped per team with filters, an API page with filters, one Configuration menu with five full-width sections, and an account page (REQ-073 to REQ-079).
- HTTPS for the interface and sign-in when a certificate is given; without one, plain HTTP on the configured addresses served token calls and reads everywhere, and write tokens were accepted over plain HTTP too (superseded at 0.6.1: HTTPS everywhere, plain HTTP only on `127.0.0.1`; REQ-015, REQ-041, REQ-043 to REQ-045).
- Example and README commands run the checks as written (REQ-080).

## Scope of 0.5.0

- Apache Camel 4 projects on Spring Boot 3.x or later: the Camel HTTP calls, the Camel REST DSL endpoints and the `@ContractProvider` decoration (REQ-116 to REQ-119, REQ-122).
- Apache HttpClient 5 (classic API) and Retrofit calls, added to the libraries of the plugin (REQ-120, REQ-121).
- A README of short usage steps, each linked to a usage document in `docs/` with every detail, and everything local working over HTTP and over HTTPS on localhost (REQ-123 and the documentation items of [usage documents](business-usage.md)).

## Scope of 0.6.0

- Community documents on GitHub: code of conduct, contributing guide, security policy, support, issue forms and pull request template (REQ-124 to REQ-126).
- Camel without Spring Boot and Camel routes in XML, read by the Maven plugin with the same checks as Spring Boot routes (REQ-127 to REQ-130; see [Apache Camel](business-camel.md)).
- A splash screen per broker version on the broker's pages and on the configuration page, with the changes of the version (REQ-131 to REQ-133; see [splash screen](business-splash.md)).
- The GitHub project page in `github_page/`, regenerated at each release, with a short introduction, three topic sections, timeline, downloads, libraries and footer (REQ-134 to REQ-144; see [project page](business-page.md)).

## Scope of 0.6.1

- Encrypted transport for every connection that leaves the machine (user, 0.6.1): remote machines get HTTPS only. Plain HTTP stays only on `127.0.0.1` for local tools, the one accepted risk. The broker makes a local certificate on request (REQ-145 to REQ-147).
- The README and the usage documents give the complete HTTPS start steps (REQ-148); the project page's Security section is updated (REQ-138).
- Rewritten for this rule (implemented): REQ-015, REQ-041, REQ-043 to REQ-045, REQ-123, REQ-138. Breaking for existing setups that reach the broker over plain HTTP from another machine.

## Scope of 1.0.1

Requested by the owner as one version, in this order: certificates and sign-in first, then analysis (the batches are in [roadmap tasks](roadmap_tasks.md)).

- Certificates and sign-in: certificate form and renewal of an expired authority, several authority files for the plugin, a sign-in lock that never shuts out an administrator, trusted proxies for the registration limit, set-up token in an owner-only file (REQ-089), certificate reload on the configuration page only (REQ-091), Docker Desktop and Windows key file checks (REQ-149 to REQ-156).
- Analysis: Camel YAML DSL, Camel 3, one more Camel HTTP component (REQ-161 to REQ-163); Gradle and Kotlin (REQ-164, REQ-165); API version read from the path and repeated publication of a version (REQ-157 to REQ-160); outage declaration over MCP (REQ-166).
- Loopback plain HTTP is kept but off by default, switched on by the operator (user, Q3): REQ-044, REQ-045, REQ-123, REQ-138, REQ-145 and REQ-148 are rewritten and implemented.
- Not in 1.0.1: the packaging and CI items of the roadmap (REQ-088, REQ-108) and the other 0.8.0 and 0.9.0 roadmap items that were not asked for; they stay in the [roadmap](roadmap.md).

## Out of scope (0.6.0)

- Camel YAML DSL, Camel 3, Camel components beyond `camel-http`; JDK `java.net.http` and Jersey clients.
- Comments, feedback forms or analytics on the project page; translations of the page.
- Splash for API or MCP clients: it is a browser page only.
- Any change to the verification rules.

## Out of scope (0.5.0)

- Camel XML or YAML DSL, Camel without Spring Boot; JDK `java.net.http` and Jersey clients (see [Apache Camel and more HTTP libraries](business-camel.md)).
- Gradle, Kotlin, databases beyond the six, and any change to the verification rules.

## Out of scope (0.4.0)

- Deleting one service on its own: services leave the broker only with their team (REQ-081). Moving a service by anyone but an administrator (REQ-082).
- Encryption of token calls and reads sent over plain HTTP (the user accepted the risk; remote machines are encrypted from 0.6.1, loopback stays plain).

## Out of scope (0.3.0)

- Moving existing data from one database engine to another.
- Outage detection by the broker itself; the outage endpoint is REST only, not in MCP (assumption).
- Impact beyond the direct neighbours of a down service.
- Database engines other than the six listed.

## Key decisions

- **Static verification**: the plugin compares published definitions. No running application and no replay of traffic.
- **Discovery by code analysis**: calls are found for every pattern of REST call, including clients set up through configuration classes and application properties or YAML, to know which endpoints are called and which parameters are passed.
- **Libraries in 0.0.1**: RestTemplate and RestClient; WebClient; OkHttp; OpenFeign and Spring `@HttpExchange` interfaces.
- **Provider naming**: `@ContractProvider("order-service")` on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. The nearest one wins.
- **Exposed endpoints**: the OpenAPI definition is generated statically by the plugin.
- **Counterpart versions by environment**: versions are recorded as deployed to environments (for example `test`, `prod`). The check targets the configured environment and falls back to the latest published version.
- **Strict by default**: a broken contract, an unannotated call, an unresolved call and an unreachable broker each fail the build; an undeclared provider is external (REQ-188). Each is configurable (fail, warn, ignore).
- **Compatibility depth**: path, method, parameters, headers, request body, and the response fields and types the client deserialises.
- **Security**: a team write token is required for writes; the token identifies the team and writes only the services its team owns; an unknown service is registered to the token's team (from 0.4.0, no service grants; a removed team takes its services with it, and an administrator can reassign a service: REQ-081, REQ-082). REST reads are open, over HTTPS from any machine (user decision: only writes need a token). Tokens are created and revoked by a writer or administrator on the configuration page, one per team (from 0.1.0). Passwords and session cookies travel only over HTTPS or over plain HTTP on loopback (REQ-043 to REQ-045); from 0.4.0 to 0.6.0 write tokens were accepted over plain HTTP too; from 0.6.1 plain HTTP is accepted only on `127.0.0.1`, and the Maven plugin accepts `http://` only to that address (REQ-015). The double-click launcher serves HTTPS on loopback with a locally generated certificate, the browser warning accepted by the operator (REQ-046); the `certificate` command makes the local set on request (REQ-146).
- **Storage**: PostgreSQL in 0.0.1 to 0.2.0. From 0.3.0 the operator chooses among six engines or an in-memory store (see [database engines](business-storage.md)).
- **Quality**: the Java side has the same gates as the Rust side.
- **Assumption**: every analysed project is Spring Boot 3.x or later.

## Out of scope (0.0.1)

- Runtime verification, traffic replay, and consumer tests that run the applications (Pact-style).
- Projects that are not Spring Boot 3.x (including Spring Boot 2.x).
- HTTP libraries beyond the six listed; non-REST protocols (gRPC, GraphQL, messaging).
- Editing contract definitions in the web page; single sign-on (user accounts and the configuration page are in 0.1.0).
- Verification of calls whose target is only known at runtime (reported as unresolved, see verification).

## Out of scope (0.2.0)

- Faults do not fail builds, change verification results or block deployments.
- Failures are not detected automatically: a person or a tool sets a service faulty.
- Notifications are not sent by e-mail or push; they show on the map and through the API and MCP.
- Notifications reach direct callers and direct dependencies only, not the whole chain.
- A signed macOS application and a Windows installer: the double click uses a plain executable in 0.2.0 (Terminal or console window).

## Known limitations (expected)

- A faulty mark stays until someone clears it, even after the service recovers (0.2.0).
- The local settings file (REQ-052) holds the database password; file permissions are the only protection (0.2.0).
- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not silently skipped.
- Strict defaults can block a build on an external provider until it is declared or given a Swagger file.
- The initial administrator `admin` / `password` is public until its password is changed: whoever reaches the broker first can take it (0.1.0, accepted by the user).
- Write tokens and passwords travel in clear on loopback `127.0.0.1` only, and only when the operator switches that listener on, readable by other programs of that machine (the accepted exception, REQ-045, 1.0.1: off by default, switched on by the operator). Reads are open to any machine that reaches the broker over HTTPS (0.4.0, user decision).
- Removing a team deletes its services; they return only when the team that takes them over registers them again (0.4.0, user decision, REQ-081). The outage and broken-contract histories are kept (assumption).
- The sign-in limit is per client address: an administrator on an address shared by many users can be refused for a while, although administrator accounts are never locked (1.0.1, REQ-155).
- Renewing an expired authority keeps its key and name: clients that trust the old file must still replace it (1.0.1, REQ-153).
- Windows key-file permissions and Docker Desktop bind mounts are only partly checked (1.0.1, REQ-149, REQ-150).
- Camel 3 projects that use Spring Boot are still refused; standalone Camel 3 is analysed (1.0.1, REQ-162).
- Kotlin services are analysed from their compiled classes only; Kotlin source files are not read (1.0.1, REQ-165).
- Browser acceptance of the authority (Chrome, Firefox, Safari) is a release check by hand, not a requirement (1.0.1).
- Two TLS crypto providers remain in the broker's dependency tree: the Cassandra driver brings a second one, so REQ-179 is postponed (1.1.0).
- Response fields and types are recorded only where the code gives a response type (REQ-181, 1.1.0); for a call without one, a breaking change of a response field is not detected.
- The dependency check of REQ-088 fails on every known advisory, whatever its severity; the owner has not chosen which classes block (1.1.0).
- The API reference is view-only: no request is sent from it (1.1.0, REQ-167). A fault description is limited to 500 characters (1.1.0, REQ-169).

## Quality requirements

- REQ-029 (implemented): The Java side has the same quality gates as the Rust side: JUnit tests, JaCoCo line coverage of at least 85 percent, every implemented requirement covered by a test annotated `// covers: REQ-NNN`, and the same version number as the Rust side in every location.

## Scope of 1.1.0

Version 1.1.0 (MINOR) builds the owner's interface request first, then the roadmap items that need no owner decision, in independent batches. Each batch leaves the project working. Status: implemented, except REQ-179 (postponed, see Known limitations).

- Batch 1, interface (implemented): REQ-078, REQ-167, REQ-168, REQ-169, REQ-170, REQ-171. The browser specs `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` are updated for the new pages and run when a headless browser is on the machine (quality item, no requirement).
- Batch 2, security checks: REQ-088, REQ-108, REQ-173, REQ-174, REQ-175 (implemented); REQ-179 (postponed).
- Batch 3, examples (implemented): REQ-176, the examples default to HTTPS on the broker's default port.
- Batch 4, build and delivery (implemented): REQ-177, REQ-178, REQ-180.
- Batch 5, verification (implemented): REQ-181, response fields and types for HttpClient 5, `camel-http` and `camel-ahc` where the code gives a response type.
- Batch 6, quality work with no requirement: make the two flaky tests deterministic (the account test on the first sign-in password change, and the Cassandra concurrent-replacement conformance test); an aggregate JaCoCo report over all Java modules, so the Java coverage figure is the true one.
- Not in 1.1.0: the roadmap items that need an owner decision, an external account, another operating system or hardware, or a release. The roadmap records each one with its reason.

## Scope of 1.2.0

Version 1.2.0 (MINOR) cleans up the service page and the API reference, as the owner asked, and adds the three features the owner chose from the roadmap. Status: implemented (REQ-182 to REQ-193).

- Service page clean-up: REQ-182 (test badge: each consumer's latest run, any environment), REQ-183 (report as faulty), REQ-184 (last five runs, whatever their outcome), REQ-185 (full page of runs), REQ-186 (version, deployments, callers and callees) — see [interface](business-ui.md).
- API reference: REQ-187 (four buttons in the service section) — see [API page](business-map.md). REQ-193 (`Add external API` button in the API menu: one, many or a folder of Swagger 2.0, OpenAPI 3.0 or 3.1 files, JSON or YAML, converted by the broker when needed; any writer or administrator, into any service) — see [API page](business-map.md).
- External providers: REQ-188 (an undeclared provider is external and listed in the build output; one, many or a folder of definition files) — see [verification](business-verification.md).
- Retention, off by default: REQ-189 (verification runs: older than 6 months or beyond 200 newer runs per consumer and service; no exception for the latest run) and REQ-190 (all audit history older than 6 months, failed runs included) — see [verification](business-verification.md) and [audit history](business-history.md). An administrator switches it on and sets the limits on the configuration page.
- Pagination: REQ-191 (REST API lists, paged on request, unpaged by default) — see [broker](business-broker.md); REQ-192 (user and team lists) — see [interface](business-ui.md).
- Not in 1.2.0: Spring Boot 2.x support (not chosen by the owner).
