# Business

The contract broker keeps the API contracts of Spring Boot services in one place and tells teams, at build time, when a change in one service would break another service that calls it or that it calls.

Status: version 2.1.0. Every requirement up to REQ-206 is implemented except REQ-179 (postponed) and REQ-206 (the example Flutter app, planned); for 2.1.0, REQ-207 to REQ-223 are implemented. The owner's open items are in the [roadmap](roadmap.md), with the order of the next versions in [roadmap tasks](roadmap_tasks.md).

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
- [Hardening and quality](business-hardening.md): security, robustness, CI and quality items of 0.4.1, and the maintenance of 1.2.1 (some built later, see the file).
- [Apache Camel and more HTTP libraries](business-camel.md): Camel 4 routes, Apache HttpClient 5 and Retrofit calls, a Camel example (0.5.0); standalone Camel and XML routes (0.6.0); Camel YAML, Camel 3 and `camel-ahc` (1.0.1).
- [Usage documents and local use](business-usage.md): the README steps, the usage documents, HTTP and HTTPS on localhost (0.5.0).
- [Community documents](business-community.md): code of conduct, contributing guide, security policy, support, issue and pull request forms (0.6.0).
- [Splash screen](business-splash.md): the version splash of the broker's pages and of the configuration page (0.6.0).
- [Project page](business-page.md): the GitHub project page with its sections, timeline, downloads and libraries (0.6.0).
- [Left for later](business-later.md): roadmap items not in 0.4.1, with the reason (owner decision, external account, other systems, new scope).
- [Certificates and sign-in](business-certificates.md): certificate form and renewal, several authority files for the plugin, sign-in lock, trusted proxies (1.0.1).
- [API versions and re-submission](business-versions.md): API version read from the path, repeated publication of a version (1.0.1).
- [Gradle and Kotlin](business-build-tools.md): Spring Boot projects built with Gradle and written in Kotlin (1.0.1).
- [Mobile apps built with Flutter](business-mobile.md): a Dart library and build-tool plugins that check the calls of Android and iOS apps against the services (2.0.1).
- [Navigation of teams, APIs and endpoints](business-navigation.md): the team tree, the API table and the endpoint list with their callers (2.1.0).

## Purpose and problems solved

- A provider changes an endpoint and breaks a consumer that nobody told.
- A consumer calls an endpoint with wrong parameters, or reads response fields that no longer exist.
- Nobody has a single view of who calls whom and which version runs in which environment.

## Parts

1. **Broker** (Rust, repository root): stores endpoint definitions (OpenAPI/Swagger), client definitions, versions deployed per environment, and verification results in the database the operator chooses (REQ-062). Exposes a REST API, a web page and a configuration page (0.1.0). It is also packaged as a container image (0.1.0).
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
- **Mobile teams that build Flutter apps** (2.0.1): the same build-time contract checks for the calls of their Android and iOS apps, with the library and the build plugins of [mobile apps](business-mobile.md).

## Scope by version (history)

Each version's requirements are in the sub-documents, each marked implemented. The scope lines below say what a version added; a later rewrite is noted in its line.

- **0.0.1**: broker storage, REST API, read-only web page, per-team token writes (REQ-001 to REQ-009, REQ-030, REQ-031); plugin publication of client and endpoint definitions, static OpenAPI generation, discovery of calls in six libraries (REQ-010 to REQ-017, REQ-032); strict contract checks in both directions, environment-based counterpart versions, configurable modes (REQ-018 to REQ-028); Java quality gates (REQ-029).
- **0.1.0**: configuration page for every runtime setting (REQ-039, REQ-040); accounts and four roles (`untrusted`, `reader`, `writer`, `admin`), registration, the initial administrator `admin` who must change its password at first sign-in (REQ-033 to REQ-038); HTTPS served by the broker and no credential sent in clear (REQ-043 to REQ-045, rewritten at 0.6.1 and 1.0.1); container image published to the GitHub Container Registry at each version tag (REQ-041, REQ-042); README reduced to the essentials, the rest in `docs/`.
- **0.2.0**: double-click start with the database set-up in the user interface, and the database shown to signed-in users (REQ-046 to REQ-048, REQ-051, REQ-052); the broker runs with no database and warns (REQ-049); every administration action is also a command (REQ-050); service aliases (REQ-053, REQ-054); interaction map, faulty services with red and yellow notifications, through the page, the REST API and MCP (REQ-055 to REQ-059); example producer and consumer (REQ-061); Java artefacts published to Maven Central at a release only (REQ-060).
- **0.3.0**: six database engines (MySQL, PostgreSQL, Cassandra, DynamoDB, Redis, SQLite) and an in-memory store; the database is used if it exists and created if not (REQ-062 to REQ-064); TLS for a database address on another machine, with an explicit opt-out (REQ-071); an outage endpoint that answers with the affected services, their severity and endpoints, and a severity on `@ContractProvider` (REQ-065 to REQ-068); an audit history of declared outages and broken contracts (REQ-069, REQ-070).
- **0.4.0**: a team's token writes only its team's services; a service is registered to the team of the token by the registration call the plugin makes first; no service grants (REQ-030, REQ-031, REQ-072); removing a team removes its services and an administrator can assign a service to another team (REQ-081, REQ-082); teams menu, map wrapped per team with filters, API page with filters, Configuration menu, account page (REQ-073 to REQ-079; the Configuration menu was rewritten at 1.1.0 and 1.2.0); the example and README commands run the checks as written (REQ-080).
- **0.5.0**: Apache Camel 4 projects on Spring Boot 3.x or later: Camel HTTP calls, Camel REST DSL endpoints, `@ContractProvider` decoration (REQ-116 to REQ-119, REQ-122); Apache HttpClient 5 (classic API) and Retrofit calls (REQ-120, REQ-121); short README usage steps linked to usage documents (REQ-123 and the documentation items).
- **0.6.0**: community documents (REQ-124 to REQ-126); Camel without Spring Boot and Camel XML routes (REQ-127 to REQ-130); a splash screen per broker version (REQ-131 to REQ-133); the GitHub project page in `github_page/`, regenerated at each release (REQ-134 to REQ-144).
- **0.6.1**: encrypted transport for every connection that leaves the machine; remote machines get HTTPS only, plain HTTP only on `127.0.0.1`; a local certificate on request (REQ-145 to REQ-147); complete HTTPS start steps (REQ-148). Breaking for setups that reached the broker over plain HTTP from another machine.
- **1.0.1**: certificates and sign-in (certificate form and renewal, several authority files for the plugin, sign-in lock that never locks an administrator, trusted proxies, set-up token in an owner-only file, certificate reload on the configuration page, Docker Desktop and Windows key checks: REQ-089, REQ-091, REQ-149 to REQ-156); analysis (Camel YAML DSL, Camel 3 standalone, `camel-ahc`, Gradle and Kotlin, API version read from the path, repeated publication, outage declared over MCP: REQ-157 to REQ-166); loopback plain HTTP kept but off by default, switched on by the operator (REQ-044, REQ-045, REQ-123, REQ-138, REQ-145, REQ-148 rewritten).
- **1.1.0**: the owner's interface request and the roadmap items that needed no owner decision, in six batches: interface (REQ-078, REQ-167 to REQ-171); security checks (REQ-088, REQ-108, REQ-173 to REQ-175); examples on HTTPS (REQ-176); build and delivery (REQ-177, REQ-178, REQ-180); verification response fields (REQ-181); quality work with no requirement (two flaky tests made deterministic, an aggregate Java coverage report). REQ-179 postponed.
- **1.2.0**: service page clean-up (REQ-182 to REQ-186), API reference buttons and the `Add external API` import (REQ-187, REQ-193), bulk external providers (REQ-188, which supersedes the build failure of REQ-018 and REQ-024), retention, off by default (REQ-189, REQ-190), pagination on request and of the user and team lists (REQ-191, REQ-192). Configuration menu has seven areas (REQ-078). Spring Boot 2.x not chosen.
- **1.2.1** (maintenance, no business feature): Java tests on the default JDK (REQ-194) and a faster test suite (REQ-195), both in the [hardening](business-hardening.md) document.
- **1.2.2** (maintenance, no requirement): withdrawn serde versions replaced; the project page tests pass during a release.
- **2.0.1**: mobile apps built with Flutter: a Dart annotation library, the Flutter command line and a Gradle plugin for Android that publish and check the calls of apps, both directions, apps on the map and service page (REQ-196 to REQ-202, REQ-205); the README picture of the splash screen floated right (REQ-204); no document says the Java artefacts are missing from Maven Central (REQ-203). The example Flutter app is planned (REQ-206).

## Key decisions

- **Static verification**: the plugin compares published definitions. No running application and no replay of traffic.
- **Discovery by code analysis**: calls are found for every pattern of REST call, including clients set up through configuration classes and application properties or YAML, to know which endpoints are called and which parameters are passed.
- **Libraries in 0.0.1**: RestTemplate and RestClient; WebClient; OkHttp; OpenFeign and Spring `@HttpExchange` interfaces. Later additions: Apache HttpClient 5, Retrofit (0.5.0), Camel (0.5.0, 0.6.0, 1.0.1).
- **Provider naming**: `@ContractProvider("order-service")` on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. The nearest one wins.
- **Exposed endpoints**: the OpenAPI definition is generated statically by the plugin.
- **Counterpart versions by environment**: versions are recorded as deployed to environments (for example `test`, `prod`). The check targets the configured environment and falls back to the latest published version.
- **Strict by default**: a broken contract, an unannotated call, an unresolved call and an unreachable broker each fail the build; an undeclared provider is external (REQ-188). Each is configurable (fail, warn, ignore).
- **Compatibility depth**: path, method, parameters, headers, request body, and the response fields and types the client deserialises.
- **Security**: a team write token is required for writes; the token identifies the team and writes only the services its team owns; an unknown service is registered to the token's team. REST reads are open, over HTTPS from any machine (user decision: only writes need a token). Tokens are created and revoked by a writer or administrator on the configuration page, one per team. Passwords and session cookies travel only over HTTPS or over plain HTTP on loopback (REQ-043 to REQ-045); the Maven plugin accepts `http://` only to `127.0.0.1` (REQ-015). The double-click launcher serves HTTPS on loopback with a locally generated certificate, the browser warning accepted by the operator (REQ-046); the `certificate` command makes the local set on request (REQ-146).
- **Storage**: PostgreSQL in 0.0.1 to 0.2.0. From 0.3.0 the operator chooses among six engines or an in-memory store (see [database engines](business-storage.md)).
- **Quality**: the Java side has the same gates as the Rust side (REQ-029).
- **Assumption**: every analysed Spring Boot project is 3.x or later. Standalone Camel projects are analysed without Spring Boot (REQ-127, REQ-162).
- **Retention**: off after the upgrade and by default; one switch on the configuration page, with the limits of REQ-189 and REQ-190 (decisions in [verification](business-verification.md)).
- **Licence** (owner's decision, 2.0.1): the project is GPL-3.0-only; the Dart annotation package `dart/contract_broker_annotations` is BSD-3-Clause; the Java `contract-annotations` module stays GPL-3.0-only. The licence text of the repository (`LICENSE`) stays GPL-3.0.

## Out of scope (current)

The roadmap lists each item with its reason; these are the main limits of the product today.

- Runtime verification, traffic replay, and consumer tests that run the applications (Pact-style).
- Projects that are not Spring Boot 3.x when they use Spring Boot (Spring Boot 2.x refused; Camel 3 with Spring Boot refused, REQ-130).
- HTTP libraries beyond those listed in the analysis documents; non-REST protocols (gRPC, GraphQL, messaging).
- Editing contract definitions in the web page; single sign-on (accounts are local).
- Calls whose target is known only at runtime: reported as unresolved, not checked.
- Faults do not fail builds, change verification results or block deployments; failures are not detected automatically; notifications are not sent by e-mail or push and reach direct callers and direct dependencies only.
- Moving existing data from one database engine to another; database engines other than the six listed.
- A single service cannot be deleted on its own, and a writer cannot move a service (REQ-081, REQ-082).
- Comments, feedback forms or analytics on the project page; translations of the page.
- Splash for API or MCP clients: it is a browser page only.
- The double click uses a plain executable: no signed macOS application and no Windows installer yet.

## Known limitations

- A faulty mark stays until someone clears it, even after the service recovers (0.2.0).
- The local settings file (REQ-052) holds the database password; file permissions are the only protection (0.2.0).
- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not silently skipped.
- An undeclared provider is external (REQ-188), so a misspelled provider name is not caught; the build output lists every provider treated as external.
- The initial administrator `admin` / `password` is public until its password is changed: whoever reaches the broker first can take it (0.1.0, accepted by the user).
- Write tokens and passwords travel in clear on loopback `127.0.0.1` only, and only when the operator switches that listener on, readable by other programs of that machine (the accepted exception, REQ-045). Reads are open to any machine that reaches the broker over HTTPS (0.4.0, user decision).
- Removing a team deletes its services; they return only when the team that takes them over registers them again (0.4.0, user decision, REQ-081). The outage and broken-contract histories are kept, unless retention is switched on (REQ-190).
- The sign-in limit is per client address: an administrator on an address shared by many users can be refused for a while, although the lock never applies to administrator accounts (1.0.1, REQ-155).
- Renewing an expired authority keeps its key and name: clients that trust the old file must still replace it (1.0.1, REQ-153).
- Windows key-file permissions and Docker Desktop bind mounts are only partly checked (1.0.1, REQ-149, REQ-150).
- Kotlin services are analysed from their compiled classes only; Kotlin source files are not read (1.0.1, REQ-165).
- Browser acceptance of the authority (Chrome, Firefox, Safari) is a release check by hand, not a requirement (1.0.1).
- Two TLS crypto providers remain in the broker's dependency tree: the Cassandra driver brings a second one, so REQ-179 is postponed (1.1.0).
- Response fields and types are recorded only where the code gives a response type (REQ-181, 1.1.0); for a call without one, a breaking change of a response field is not detected.
- The dependency check of REQ-088 fails on every known security advisory, whatever its severity; the owner has not chosen which classes block (1.1.0).
- The API reference is view-only: no request is sent from it (1.1.0, REQ-167). A fault description is limited to 500 characters (1.1.0, REQ-169).
- Retention, once switched on, deletes past evidence: verification runs beyond the limits, and audit history and failed runs beyond the audit months (REQ-189, REQ-190). The latest run of a consumer has no exception (Q10 of 1.2.0), so the consumer has no result until its next run.

## Quality requirements

- REQ-029 (implemented): The Java side has the same quality gates as the Rust side: JUnit tests, JaCoCo line coverage of at least 85 percent, every implemented requirement covered by a test annotated `// covers: REQ-NNN`, and the same version number as the Rust side in every location.

## Scope of 1.1.0

Version 1.1.0 (MINOR) builds the owner's interface request first, then the roadmap items that need no owner decision, in independent batches. Each batch leaves the project working. Status: implemented, except REQ-179 (postponed, see Known limitations).

- Batch 1, interface: REQ-078, REQ-167 to REQ-171. The browser specs `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` are updated for the new pages and run when a headless browser is on the machine (quality item, no requirement).
- Batch 2, security checks: REQ-088, REQ-108, REQ-173, REQ-174, REQ-175; REQ-179 postponed.
- Batch 3, examples: REQ-176, the examples default to HTTPS on the broker's default port.
- Batch 4, build and delivery: REQ-177, REQ-178, REQ-180.
- Batch 5, verification: REQ-181, response fields and types for HttpClient 5, `camel-http` and `camel-ahc` where the code gives a response type.
- Batch 6, quality work with no requirement (two flaky tests made deterministic, an aggregate JaCoCo report over all Java modules): delivered in 1.1.0.
- Not in 1.1.0: the roadmap items that need an owner decision, an external account, another operating system or hardware, or a release.

## Scope of 1.2.0

Version 1.2.0 (MINOR) cleans up the service page and the API reference, as the owner asked, and adds the three features the owner chose from the roadmap. Status: implemented (REQ-182 to REQ-193).

- Service page clean-up: REQ-182 (test badge: each consumer's latest run, any environment), REQ-183 (report as faulty), REQ-184 (last five runs, whatever their outcome), REQ-185 (full page of runs), REQ-186 (version, deployments, callers and callees) — see [interface](business-ui.md).
- API reference: REQ-187 (four buttons in the service section) and REQ-193 (`Add external API` in the API menu: one, many or a folder of Swagger 2.0, OpenAPI 3.0 or 3.1 files, JSON or YAML, converted by the broker when needed; any writer or administrator, into any service) — see [API page](business-map.md).
- External providers: REQ-188 (an undeclared provider is external and listed in the build output; one, many or a folder of definition files) — see [verification](business-verification.md).
- Retention, off by default: REQ-189 (verification runs older than 6 months or beyond 200 newer runs per consumer and service) and REQ-190 (all audit history older than 6 months, failed runs included) — see [verification](business-verification.md) and [audit history](business-history.md). An administrator switches it on and sets the limits on the configuration page.
- Pagination: REQ-191 (REST API lists, paged on request, unpaged by default) — see [broker](business-broker.md); REQ-192 (user and team lists) — see [interface](business-ui.md).
- Not in 1.2.0: Spring Boot 2.x support (not chosen by the owner).

## Scope of 2.1.0

Version 2.1.0 (MINOR) follows the owner's request of the same version. Status: implemented (REQ-207 to REQ-223); see each sub-document.

- Contract rules: a consumer of a provider with no definition gets a WARNING, not a failure (REQ-207); a consumer may omit optional data and must send mandatory data; a provider may drop data nobody sends or expects (REQ-208, REQ-209); the annotations library flags EXPECTED data on both sides, and standard annotations such as `@NotNull` count (REQ-210, REQ-211) — see [verification](business-verification.md).
- Certificates: the chain sent with the server certificate (REQ-212); more fields on the certificate form (REQ-213); an uploaded certificate, key and chain (REQ-214) — see [certificates](business-certificates.md).
- Navigation: the team tree, the API table and the endpoint list with the callers (REQ-215 to REQ-217) — see [navigation](business-navigation.md). The map does not change.
- Plugin: disabled by default, enabled by one parameter (REQ-218) — see [Maven plugin](business-plugin.md).
- README: the chapter `Usage - Advanced topics` with the local stack, the release-branch CI, the MCP and the broker API (REQ-219 to REQ-223) — see [usage](business-usage.md).
