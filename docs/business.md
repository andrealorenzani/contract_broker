# Business

The contract broker keeps the API contracts of Spring Boot services in one place and tells teams, at build time, when a change in one service would break another service that calls it or that it calls.

Sub-documents:
- [Broker](business-broker.md): the shared store, its REST API, its web page, its security.
- [Maven plugin](business-plugin.md): what the plugin publishes after the build and how it finds the calls.
- [Verification](business-verification.md): the checks at test time, the breaking-change rules, the modes.
- [Accounts and roles](business-access.md): registration, the four roles, the initial administrator (0.1.0).
- [Configuration page](business-ui.md): the browser page that configures the broker (0.1.0).

## Purpose and problems solved

- A provider changes an endpoint and breaks a consumer that nobody told.
- A consumer calls an endpoint with wrong parameters, or reads response fields that no longer exist.
- Nobody has a single view of who calls whom and which version runs in which environment.

## Parts

1. **Broker** (Rust, repository root): stores endpoint definitions (OpenAPI/Swagger), client definitions, versions deployed per environment, and verification results in PostgreSQL. Exposes a REST API, a read-only web page and, from 0.1.0, a configuration page. It is also packaged as a container image (0.1.0).
2. **Maven plugin** (Java, `java/`): after the build, analyses the built project and publishes its outgoing calls and its exposed endpoints to the broker. At test time it checks both directions against the broker.

## Users

- **Backend developers** of Spring Boot services: see contract breaks in their own build, before merging.
- **Team leads and release managers**: see who calls whom, what runs where, and the verification history.
- **CI pipeline operators**: configure the broker URL, their team's write token and the environment of each build.
- **Broker administrators**: sign in to the configuration page to manage users, roles, teams, write tokens and service grants (0.1.0).
- **Registered users** (untrusted until promoted): an account that sees nothing until an administrator gives it a role (0.1.0).
- **Owners of external APIs** (outside the organisation): their Swagger file can be attached by a team, so calls to them are checked too.

## Scope of 0.0.1

Everything below is implemented in 0.0.1. Requirements are in the sub-documents, each marked implemented.

- Broker storage, REST API, read-only web page, per-team token writes (REQ-001 to REQ-009, REQ-030, REQ-031).
- Plugin publication of client and endpoint definitions, static OpenAPI generation, discovery of calls in six libraries and their configuration (REQ-010 to REQ-017, REQ-032).
- Strict contract checks in both directions, environment-based counterpart versions, configurable modes (REQ-018 to REQ-028).
- Quality gates of the Java side (REQ-029).

## Scope of 0.1.0

- Configuration page: every runtime setting of the broker is changed in a browser page of the broker (REQ-039, REQ-040).
- Accounts and four roles (`untrusted`, `reader`, `writer`, `admin`); registration; the initial administrator `admin`, who must change its password at first sign-in (REQ-033 to REQ-038).
- HTTPS served by the broker itself, and no credential sent in clear (REQ-043 to REQ-045). The REST API stays open to reads; only the web page needs a signed-in account, see [accounts and roles](business-access.md).
- Container image: a Dockerfile, published to the GitHub Container Registry at each version tag (REQ-041, REQ-042).
- README reduced to What the project is, Installation, Usage (with a code example), Documentation and License. The rest moves to a document in `docs/`, linked from Documentation (documentation item, not a requirement).

## Key decisions

- **Static verification**: the plugin compares published definitions. No running application and no replay of traffic.
- **Discovery by code analysis**: calls are found for every pattern of REST call, including clients set up through configuration classes and application properties or YAML, to know which endpoints are called and which parameters are passed.
- **Libraries in 0.0.1**: RestTemplate and RestClient; WebClient; OkHttp; OpenFeign and Spring `@HttpExchange` interfaces.
- **Provider naming**: `@ContractProvider("order-service")` on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. The nearest one wins.
- **Exposed endpoints**: the OpenAPI definition is generated statically by the plugin.
- **Counterpart versions by environment**: versions are recorded as deployed to environments (for example `test`, `prod`). The check targets the configured environment and falls back to the latest published version.
- **Strict by default**: a broken contract, an unannotated call, an unresolved call, an undeclared provider and an unreachable broker each fail the build. Each is configurable (fail, warn, ignore).
- **Compatibility depth**: path, method, parameters, headers, request body, and the response fields and types the client deserialises.
- **Security**: a bearer token limited to one team's services is required for writes; REST reads are open. Tokens are created and revoked by a writer or administrator on the configuration page, one per team (from 0.1.0). From 0.1.0 the broker serves HTTPS itself and credentials are never sent in clear; plain HTTP is only for loopback without a certificate (REQ-043 to REQ-045); the Maven plugin alone may opt in to plain HTTP (REQ-015).
- **Storage**: PostgreSQL.
- **Quality**: the Java side has the same gates as the Rust side.
- **Assumption**: every analysed project is Spring Boot 3.x or later.

## Out of scope (0.0.1)

- Runtime verification, traffic replay, and consumer tests that run the applications (Pact-style).
- Projects that are not Spring Boot 3.x (including Spring Boot 2.x).
- HTTP libraries beyond the six listed; non-REST protocols (gRPC, GraphQL, messaging).
- Editing contract definitions in the web page; single sign-on (user accounts and the configuration page are in 0.1.0).
- Verification of calls whose target is only known at runtime (reported as unresolved, see verification).

## Known limitations (expected)

- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not silently skipped.
- Strict defaults can block a build on an external provider until it is declared or given a Swagger file.
- The initial administrator `admin` / `password` is public until its password is changed: whoever reaches the broker first can take it (0.1.0, accepted by the user).

## Quality requirements

- REQ-029 (implemented): The Java side has the same quality gates as the Rust side: JUnit tests, JaCoCo line coverage of at least 85 percent, every implemented requirement covered by a test annotated `// covers: REQ-NNN`, and the same version number as the Rust side in every location.
