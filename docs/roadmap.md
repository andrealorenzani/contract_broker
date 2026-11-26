# Roadmap

Ideas for future versions, grouped by area. Each item names the version it comes from.

## Features

- **Single sign-on** — accounts are local to the broker and their passwords are set by hand; an external identity provider would remove that manual work (source: 0.0.1, postponed in the business scope).
- **Custom roles** — 0.1.0 has four fixed roles (`untrusted`, `reader`, `writer`, `admin`); roles built from a list of rights would fit other organisations (source: 0.1.0, business decision).
- **Sign-in for REST reads** — the REST API stays open to reads in 0.1.0, so an untrusted account can read everything it shows; requiring an account for reads would close that gap (source: 0.1.0, business decision).
- **Audit log of configuration changes** — changes made on the configuration page leave no record of who changed what (source: 0.1.0, postponed in the business scope).
- **Broker-side Swagger 2.0 conversion** — only the Maven plugin converts Swagger 2.0 files in 0.0.1; the broker could convert them too (source: 0.0.1, postponed in the architecture decisions).
- **Gradle support** — the Maven plugin only covers Maven builds (source: 0.0.1, out of scope).
- **Spring Boot 2.x support** — projects on Spring Boot 2.x are refused today (source: 0.0.1, out of scope).
- **Spring Boot 4 and Jackson 3 support** — Spring Boot 4 may use the Jackson 3 annotation packages; to check on a fixture and cover both packages if needed (source: 0.0.1, architecture risk).
- **More HTTP libraries** — Apache HttpClient and Retrofit are not analysed yet (source: 0.0.1, out of scope).
- **Internal certificate authority file for the plugin** — the Maven plugin trusts only the JDK trust store, so an internal certificate authority must be added to it by hand; a plugin property for a CA file would ease this (source: 0.1.0, architecture decision).
- **Other protocols** — gRPC, GraphQL and messaging contracts are not checked (source: 0.0.1, out of scope).
- **Editing in the web page** — the web page is read-only for contract definitions (source: 0.0.1, out of scope).
- **Pagination of the lists** — the REST API list responses and the user and team lists of the configuration page are not paged, which would matter for large catalogues (source: 0.0.1 and 0.1.0, known limitation).
- **Accounts cannot be deleted** — an account can only be disabled, so the user list only grows (source: 0.1.0, business future work).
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

- **First registry push** — the publication to the GitHub Container Registry and the package visibility are unproven until the first `v*` tag; if the push is refused, REQ-042 reopens (source: 0.1.0, code).
- **Other container registries** — 0.1.0 publishes the image to the GitHub Container Registry only; Docker Hub or another registry would reach other users (source: 0.1.0, business future work).
- **Multi-architecture container images** — REQ-041 and REQ-042 do not state the processor architectures; images for several architectures would run on more hosts (source: 0.1.0, business future work).
- **Container health check** — the image has no health check, so an orchestrator cannot tell a stuck broker from a working one; it needs the health route (source: 0.1.0, architecture).
- **Base image digest pinning** — the Dockerfile names the distroless base by tag; pinning its digest would make the image build reproducible (source: 0.1.0, architecture security).
- **Container job waits for the Java job** — the container image job does not depend on the Java job, so an image can be published while the Java checks fail; a dependency between the two jobs would stop that (source: 0.1.1, CI review).
- **Shading of plugin dependencies** — the plugin's libraries (ASM, Jackson, swagger-models, the Swagger converter) are not relocated, so they may clash with Maven's own libraries; the transitive libraries of swagger-parser may clash too, and need checking (source: 0.0.1, architecture risk).
- **Split the first version into batches** — the first version covers the broker, the six HTTP libraries, the two-way checks, the web page and team tokens, which is a high delivery risk; the batches are set at the release (source: 0.0.1, risk).

## Security

- **E-mail confirmation of registration** — accounts are created without proof of an e-mail address; a confirmation step would limit fake accounts (source: 0.1.0, business future work).
- **Hidden input for set-password** — `admin user set-password` reads the password from standard input and shows what is typed (source: 0.1.0, code).
- **Two-factor sign-in** — the sign-in uses a password only; a second factor would protect the configuration page (source: 0.1.0, business future work).
- **Password policy beyond length** — 0.1.0 requires at least 12 characters; complexity or breach checks would strengthen passwords (source: 0.1.0, business future work).
- **Login rate limit** — the broker does not limit failed sign-in attempts; a limit would slow password guessing (source: 0.1.0, business future work).
- **Registration rate limit** — registration answers 409 for a taken name, so it discloses which names exist; a rate limit would slow name probing (source: 0.1.0, architecture decision).
- **Automatic certificate issuance** — the broker uses the certificate and key the operator provides; issuing them itself would remove the manual renewal (source: 0.1.0, architecture decision).
- **Certificate reload without restart** — renewing the certificate needs a restart today; a reload would avoid the downtime (source: 0.1.0, known limitation).
- **Near-expiry warning at start-up** — the broker starts silently with a certificate that expires soon; a log warning would give time to renew (source: 0.1.0, architecture).
- **OCSP stapling** — the broker does not send certificate status responses to clients; stapling would speed the revocation check (source: 0.1.0, known limitation).
- **Dependency vulnerability scan in CI** — `cargo audit` or `cargo deny` for Rust and a vulnerability scan for the Java dependencies are not run yet (source: 0.0.1, architecture security).
- **Per-client rate limit** — the broker does not limit the request rate of each client yet (source: 0.0.1, architecture).

## Quality

- **Measure the non-functional targets** — the targets (broker read p95 under 200 ms, plugin analysis under 60 s on 500 classes) are not measured yet (source: 0.0.1, architecture quality).
- **Several broker instances** — the stateless design should allow several instances on one database; this is not tested yet (source: 0.0.1, architecture).
- **Tests for the header timeout and TLS 1.2 refusal** — confirm that tests cover the 30-second request header timeout and the refusal of TLS 1.2 clients (source: 0.1.0, code).
- **ANSI colour codes in logs** — log lines carry colour codes even when written to a file or a pipe (source: 0.1.0, code).
- **Confirm the first CI run on 0.1.1** — the Google mirror and the Maven cache changes are unproven until the first CI run after 0.1.1 is green; check the logs and the mirror use (source: 0.1.1, CI fix).
- **Cached Maven repository grows** — the restored Maven cache keeps old versions of the dependencies, so it grows over time; a periodic cleanup or a fresh key would bound it (source: 0.1.1, CI fix).
- **Lint the workflow file** — `actionlint` is not run on `.github/workflows/build.yml`, so a broken workflow is found only when it runs; adding it to the checks would catch that earlier (source: 0.1.1, CI review).
- **Health route** — the broker has no health route for load balancers and orchestrators (source: 0.0.1, known limitation).
- **Automated test for the page JavaScript** — the scripts of the configuration page are checked by hand; a browser test would catch regressions (source: 0.1.0, architecture quality).
- **Safari with Secure cookies over loopback HTTP** — Safari may refuse the Secure session cookie on plain loopback HTTP, so sign-in may fail there; test it on Safari and document the result (source: 0.1.0, architecture risk).

## Not planned

- **Self-signed certificate for local trials** — the broker never generates a certificate, and no option turns the loopback rule off; local trials use plain HTTP on loopback. A generated certificate would teach clients to accept untrusted certificates and let a fake broker pass (source: 0.1.0, user decision).
