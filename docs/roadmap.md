# Roadmap

Ideas for future versions, grouped by area. Each item names the version it comes from.

## Features

- **SSO and external identity provider for tokens** — write tokens are created by administrators today; an external identity provider would remove manual token handling (source: 0.0.1, postponed in the business scope).
- **Administrator login and accounts** — administration is done by the broker operators today; a login would give each administrator a personal account (source: 0.0.1, postponed in the business scope).
- **Remote administration API** — administration is a command-line tool on the broker host; an HTTP admin API would allow remote administration (source: 0.0.1, architecture decision).
- **Broker-side Swagger 2.0 conversion** — only the Maven plugin converts Swagger 2.0 files in 0.0.1; the broker could convert them too (source: 0.0.1, postponed in the architecture decisions).
- **Gradle support** — the Maven plugin only covers Maven builds (source: 0.0.1, out of scope).
- **Spring Boot 2.x support** — projects on Spring Boot 2.x are refused today (source: 0.0.1, out of scope).
- **Spring Boot 4 and Jackson 3 support** — Spring Boot 4 may use the Jackson 3 annotation packages; to check on a fixture and cover both packages if needed (source: 0.0.1, architecture risk).
- **More HTTP libraries** — Apache HttpClient and Retrofit are not analysed yet (source: 0.0.1, out of scope).
- **Other protocols** — gRPC, GraphQL and messaging contracts are not checked (source: 0.0.1, out of scope).
- **Editing in the web page** — the web page is read-only in 0.0.1 (source: 0.0.1, out of scope).
- **Pagination of the REST API** — list responses are not paged, which would matter for large catalogues (source: 0.0.1, known limitation).
- **Retention of verification runs** — verification runs are kept without limit, so the database grows; a retention rule would bound it (source: 0.0.1, known limitation).
- **Externally declared Swagger files in REQ-015** — REQ-015 does not yet name the `externalSwaggers` setting that the plugin offers; add it to the requirement (source: 0.0.1, open item).

## Verification

- **Runtime or replay verification** — checks that run the application or replay traffic would catch what static analysis misses (source: 0.0.1, out of scope).
- **Calls computed only at runtime** — calls whose target is known only at runtime are reported as unresolved; a better way to resolve them would reduce the unresolved findings (source: 0.0.1, known limitation).
- **Shallow constant propagation** — constant propagation stops at depth 3, so some real URL constructions are reported as unresolved; measure the unresolved calls on a real project before deepening it (source: 0.0.1, architecture risk).
- **Path parameters matched by position** — path template parameters are compared by position, not by name; user documentation must state it until names are compared (source: 0.0.1, known limitation).
- **Strict defaults for many external providers** — teams with many external providers may be blocked until each is declared or given a Swagger file; a bulk declaration would ease the first adoption (source: 0.0.1, known limitation).
- **External providers without a declared file** — an external provider with no file in the POM is validated only if the broker holds a file for that service and exact version (source: 0.0.1, known limitation).
- **Verify reads only declared files** — `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files (source: 0.0.1, known limitation).
- **Meta-annotations and interface dispatch** — annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes (source: 0.0.1, known limitation).
- **Typed bodies for OkHttp and WebClient** — request and response bodies of OkHttp and WebClient BodyInserters are untyped, so they are not compared (source: 0.0.1, known limitation).
- **Configuration properties of list and map type** — list and map properties, and `@ConfigurationProperties` on `@Bean` methods, are not read (source: 0.0.1, known limitation).
- **Kotlin analysis** — Kotlin projects are not tested (source: 0.0.1, known limitation).
- **Enum values, nullability, cookies and non-JSON content in the comparison** — the breaking-change comparison does not cover them yet (source: 0.0.1, known limitation).

## Packaging

- **Broker container image** — the broker is delivered as an executable only in 0.0.1; a container image would ease deployment (source: 0.0.1, architecture).
- **Shading of plugin dependencies** — the plugin's libraries (ASM, Jackson, swagger-models, the Swagger converter) are not relocated, so they may clash with Maven's own libraries; the transitive libraries of swagger-parser may clash too, and need checking (source: 0.0.1, architecture risk).
- **Split the first version into batches** — the first version covers the broker, the six HTTP libraries, the two-way checks, the web page and team tokens, which is a high delivery risk; the batches are set at the release (source: 0.0.1, risk).

## Security

- **Dependency vulnerability scan in CI** — `cargo audit` or `cargo deny` for Rust and a vulnerability scan for the Java dependencies are not run yet (source: 0.0.1, architecture security).
- **Per-client rate limit** — the broker does not limit the request rate of each client yet (source: 0.0.1, architecture).
- **Header read timeout** — the broker sets no timeout for reading request headers; a reverse proxy should provide it (source: 0.0.1, known limitation).
- **One write token per team, wording** — REQ-030 states one write token per team; its wording is to be confirmed with the owner (source: 0.0.1, open item).

## Quality

- **Measure the non-functional targets** — the targets (broker read p95 under 200 ms, plugin analysis under 60 s on 500 classes) are not measured yet (source: 0.0.1, architecture quality).
- **Several broker instances** — the stateless design should allow several instances on one database; this is not tested yet (source: 0.0.1, architecture).
- **Health route** — the broker has no health route for load balancers and orchestrators (source: 0.0.1, known limitation).
