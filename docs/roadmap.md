# Roadmap

Ideas for future versions, grouped by area. Each item names the version it comes from.

## Features

- **Delete a single service and self-move by writers** — a writer cannot yet delete one service or move one to another team, and an administrator moves services only with `admin service assign` or the configuration page; the rule for who may move or delete a single service, and whether a service may be moved to the team that already owns it, is open. Owner decision: yes (who may move or delete a service). (source: 0.4.0, postponed from the 0.4.0 request).
- **Removal and assignment event log** — removing a team and moving a service leave no history, so only the logs show who did them; a team event log would keep it. Owner decision: no. (source: 0.4.0, known limitation).
- **Archive never deleted** — the broken-contract archive of a removed team keeps its findings, with no time limit and no way to edit or delete them. Owner decision: yes (retention rule and who may delete). (source: 0.4.0, known limitation).
- **Favicon** — the web pages have no favicon, so browsers show a generic icon. Owner decision: yes (the icon design). (source: 0.4.0, open item).
- **Map folding for crowded maps** — a large map wrapped per team can become hard to read; folding groups or services would keep it usable (source: 0.4.0, postponed from the 0.4.0 request).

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
- **Automatic fault detection** — faults are set by a person or a tool; detecting failures automatically would remove that work (source: 0.2.0, out of scope).
- **Fault notifications by e-mail or push** — notifications show on the map and through the API and MCP only (source: 0.2.0, out of scope).
- **Fault notifications beyond direct callers** — notifications reach direct callers and direct dependencies only, not the whole chain (source: 0.2.0, out of scope).
- **Effects of faults on verification** — faults do not fail builds, change verification results or block deployments; a later version could decide otherwise (source: 0.2.0, out of scope).
- **Map size** — the interaction map is not aimed at thousands of services; filtering or paging the map would be needed for very large catalogues (source: 0.2.0, known limitation).
- **Alias limit** — an alias is limited to 100 characters, and an alias equal to the service own name is accepted; a stricter rule would be clearer (source: 0.2.0, known limitation).
- **Set-up failure reason** — the set-up page does not show why a saved database failed to connect; the reason is only in the terminal log (source: 0.2.0, known limitation).
- **Outage declaration over MCP** — a service that goes down declares it through the REST endpoint only; an MCP operation would let assistants and tools declare it too (source: 0.3.0, postponed in the business scope).
- **Moving data between database engines** — changing the engine or the database does not move existing data; a migration would let an operator switch engines without losing the history (source: 0.3.0, out of scope).
- **Retention of the audit history** — the audit history is kept without a time limit and cannot be deleted; a retention rule would bound it (source: 0.3.0, business assumption).
- **Redis cluster** — 0.3.0 supports a single Redis server only; cluster support would need its own key layout and client set-up (source: 0.3.0, known limitation).
- **Billing mode for DynamoDB** — DynamoDB tables use on-demand billing, so the cost of each request falls on the owner's AWS account; a choice of billing mode would let the owner control it (source: 0.3.0, architecture decision).
- **Outage reports by monitoring tools** — a provider's outage needs a token whose scope covers that provider, so the provider's own team reports it; a shared reporting token for monitoring tools would need a new scope (source: 0.3.0, architecture security).

- **Orphan chunk sweep** — a failed publication leaves its documents and chunks in the database and nothing removes them at start-up; a sweep would give that space back (source: 0.3.0, known limitation).
- **Paging inside the stores** — reads of the Cassandra and DynamoDB stores are bounded by the service scope of each collection and are not paged inside the engine; paging would bound large reads (source: 0.3.0, known limitation).
- **Memory engine on the settings page** — the settings page lists the memory engine also off loopback, where the server refuses it; the page should hide it there (source: 0.3.0, deviation as built).

## Performance

- **Cassandra core partition growth** — the `core` partition holds the verification results and the outage history and is never purged, so it grows with use; a purge rule or a split of the partition would bound it. Owner decision: yes (retention rule). (source: 0.4.0, known limitation).
- **Key-value contention load test** — every write on the key-value engines depends on two shared records, so simultaneous writes retry; a load test would measure the retries and the response time. Owner decision: no. (source: 0.4.0, known limitation).
- **DynamoDB limits** — a transaction holds at most 100 actions, and `meta/names` keeps all the names in one item of 400 KB (about 3 000 long names); both limits are unverified against AWS, and a larger catalogue would need another layout. Owner decision: no. (source: 0.4.0, architecture risk).
- **Key-value backfill alignment** — former grants go to the team with the first name in byte order on key-value engines, but to the team with the lowest id on SQL engines; one rule would make the upgrade the same on every engine. Owner decision: yes (which rule to keep). (source: 0.4.0, deviation as built).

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
- **Double-click start per platform** — the double-click start depends on each operating system and needs its own packaging and checks (source: 0.2.0, business future work).
- **Maven Central set-up** — before the first publishing release the owner must add the namespace TXT record in the Sonatype Central Portal and set the repository secrets `CENTRAL_USERNAME` and `CENTRAL_PASSWORD` (portal token), and `GPG_PRIVATE_KEY` and `GPG_PASSPHRASE` ; the publishing job and the example CI job have never run, and a version published to Maven Central cannot be changed or deleted (source: 0.2.0, business and architecture future work; known limitation).
- **Signed and notarised macOS app** — the macOS executables are not signed or notarised, and a signed app needs an Apple Developer membership; a signed app would open without the Gatekeeper steps (source: 0.2.0, architecture decision).
- **Windows SmartScreen warning** — the Windows executable is not signed, so SmartScreen warns on first start (source: 0.2.0, architecture known limitation).

- **Cargo features per database engine** — the drivers of all engines are built into the executable; cargo features would let a build include only the engines it needs, reducing size and build time (source: 0.3.0, architecture risk).
- **One TLS crypto provider** — the build links two rustls crypto providers; using one would simplify the dependency tree (source: 0.3.0, architecture).
- **macOS and Windows builds with the new dependencies** — the macOS and Windows executables have not been compiled with the new database drivers yet (source: 0.3.0, open item).

## Security

- **Protection for calls over plain HTTP** — in 0.4.0 reads and write tokens are accepted over plain HTTP without encryption, so team tokens travel in clear on the network without a certificate; a protection for these calls is open. Owner decision: yes (keep the risk, or require TLS for team tokens). (source: 0.4.0, known limitation and user decision on reads over plain HTTP).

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
- **Database password protection** — the database password is stored in a local settings file protected only by file permissions; the operating system's secret store would be safer (source: 0.2.0, business future work).
- **Launch address in the process list** — while the set-up runs, the launch address with its token is visible in the process list to other local users; a token passed another way would hide it (source: 0.2.0, known limitation).
- **Host name check behind a reverse proxy** — plain HTTP and the launcher refuse a Host header that does not name the listener, so a reverse proxy that keeps the public Host is refused; a setting for the allowed host names would fix it (source: 0.2.0, known limitation).

- **Warning for the database opt-out** — the broker starts silently with the unencrypted database opt-out; a log warning would make the risk visible (source: 0.3.0, review of the TLS rule).
- **TLS rule in the store connection** — the rule is applied by the settings before a connection, while the PostgreSQL store connect function applies none, so a new caller could skip it (source: 0.3.0, code review).
- **Cassandra nodes found from a loopback contact point** — nodes found from a loopback contact point would be reached without TLS; read in the code, not tested (source: 0.3.0, code review).
- **DynamoDB endpoint over plain HTTP** — confirm that an endpoint URL typed in the set-up form follows the plain-HTTP rule as intended (source: 0.3.0, open item).

## Quality

- **Measure the non-functional targets** — the targets (broker read p95 under 200 ms, plugin analysis under 60 s on 500 classes) are not measured yet, and neither is the response time of the map (source: 0.0.1 and 0.2.0, architecture quality).
- **Several broker instances** — the stateless design should allow several instances on one database; this is not tested yet (source: 0.0.1, architecture).
- **Tests for the header timeout and TLS 1.2 refusal** — confirm that tests cover the 30-second request header timeout and the refusal of TLS 1.2 clients (source: 0.1.0, code).
- **ANSI colour codes in logs** — log lines carry colour codes even when written to a file or a pipe (source: 0.1.0, code).
- **Confirm the first CI run on 0.1.1** — the Google mirror and the Maven cache changes are unproven until the first CI run after 0.1.1 is green; check the logs and the mirror use (source: 0.1.1, CI fix).
- **Cached Maven repository grows** — the restored Maven cache keeps old versions of the dependencies, so it grows over time; a periodic cleanup or a fresh key would bound it (source: 0.1.1, CI fix).
- **Lint the workflow file** — `actionlint` is not run on `.github/workflows/build.yml`, so a broken workflow is found only when it runs; adding it to the checks would catch that earlier (source: 0.1.1, CI review).
- **Health route** — the broker has no health route for load balancers and orchestrators (source: 0.0.1, known limitation).
- **JavaScript and browser tests in CI** — the scripts of the configuration page and the map drawn in the browser are checked by hand; a browser test would catch regressions, and the client-side filter logic of the map and the API page has no JavaScript test runner yet, so only served-asset checks cover it. Owner decision: no. (source: 0.1.0, 0.2.0 and 0.4.0, architecture quality).
- **Safari and Chromium checks** — Safari may refuse the Secure session cookie on plain loopback HTTP, so sign-in may fail there, and Chromium is not checked on it; test both browsers and document the result. Owner decision: no. (source: 0.1.0 and 0.4.0, architecture risk).
- **Check on a Mac and in browsers before release** — check by hand that Finder opens the macOS executable and that the release notes give the Gatekeeper allow step, that Safari, Chrome and Firefox accept the launcher certificate after the warning, and that the set-up, configuration and map pages work in a browser (source: 0.2.0, architecture risk and manual checks).
- **Scripted example run** — the end-to-end run of the example producer and consumer is manual; a scripted run would catch breakages in the distribution (source: 0.2.0, architecture quality).
- **Docker for the Rust coverage gate** — the Rust tests of the database engines run against PostgreSQL, MySQL, Cassandra, DynamoDB Local and Redis containers, so the coverage gate needs Docker on the machine (source: 0.3.0, architecture quality).
- **Licence and advisory check of the new dependencies** — the dependency trees of the new database drivers are checked for licences by hand; an automated licence and advisory check would keep it current (source: 0.3.0, architecture security).
- **Size and build time at release** — measure the container image size, the executable size and the build time at each release, since the new database drivers add weight (source: 0.3.0, architecture risk).

- **Real-environment tests of the new engines and TLS** — not tested yet: the real AWS DynamoDB, a multi-node Cassandra cluster, TLS to MySQL, Redis and Cassandra, TLS conformance tests, and the new page fields and the history page in a real browser. Owner decision: no. (source: 0.3.0 and 0.4.0, architecture quality).
- **Retry for the database images in CI** — the CI pulls five database images with no retry, so one failed pull fails the job (source: 0.3.0, CI review).

## Not planned

- **Self-signed certificate for local trials** — the broker never generates a certificate (the double-click launcher does, for its own loopback address), and local trials use plain HTTP, which the broker serves without a certificate on any address (0.4.0). A generated certificate would teach clients to accept untrusted certificates and let a fake broker pass (source: 0.1.0, user decision).
