# Roadmap

Ideas for future versions, grouped by area. Each item names the version it comes from.

## Features

- **Delete a single service and self-move by writers** — a writer cannot yet delete one service or move one to another team, and an administrator moves services only with `admin service assign` or the configuration page; the rule for who may move or delete a single service, and whether a service may be moved to the team that already owns it, is open. Owner decision: yes (who may move or delete a service). (source: 0.4.0, postponed from the 0.4.0 request).
- **Removal and assignment event log** — removing a team and moving a service leave no history, so only the logs show who did them; a team event log would keep it. Owner decision: no. (source: 0.4.0, known limitation).
- **Archive never deleted** — the broken-contract archive of a removed team keeps its findings, with no time limit and no way to edit or delete them. Owner decision: yes (retention rule and who may delete). (source: 0.4.0, known limitation).
- **Favicon** — the web pages have no favicon, so browsers show a generic icon. Owner decision: yes (the icon design). (source: 0.4.0, open item).
- **Map folding for crowded maps** — a large map wrapped per team can become hard to read; folding groups or services would keep it usable (source: 0.4.0, postponed from the 0.4.0 request).

- **Splash shown once per origin** — the splash is remembered per browser and per origin (scheme, host and port), so the HTTPS listener and the plain token listener each show it once; accepted as built (source: 0.6.0, architecture decision).
- **Single sign-on** — accounts are local to the broker and their passwords are set by hand; an external identity provider would remove that manual work (source: 0.0.1, postponed in the business scope).
- **Custom roles** — 0.1.0 has four fixed roles (`untrusted`, `reader`, `writer`, `admin`); roles built from a list of rights would fit other organisations (source: 0.1.0, business decision).
- **Sign-in for REST reads** — the REST API stays open to reads in 0.1.0, so an untrusted account can read everything it shows; requiring an account for reads would close that gap (source: 0.1.0, business decision).
- **Broker-side Swagger 2.0 conversion** — only the Maven plugin converts Swagger 2.0 files in 0.0.1; the broker could convert them too (source: 0.0.1, postponed in the architecture decisions).
- **Gradle support** — the Maven plugin only covers Maven builds (source: 0.0.1, out of scope).
- **Spring Boot 2.x support** — projects on Spring Boot 2.x are refused today (source: 0.0.1, out of scope).
- **Other protocols** — gRPC, GraphQL and messaging contracts are not checked (source: 0.0.1, out of scope).
- **Camel YAML DSL** — Camel routes written in YAML are not analysed; the Java DSL is covered by 0.5.0 and the XML DSL is covered by 0.6.0 (source: 0.6.0, postponed from the 0.6.0 request).
- **Camel 3** — a Spring Boot 3 project with Camel 3 on the classpath stops the build with a clear message; their analysis is not planned yet (source: 0.6.0, postponed from the 0.6.0 request).
- **Other Camel components** — only `camel-http` is analysed; other Camel components are not checked (source: 0.5.0, postponed from the 0.5.0 request).
- **JDK HTTP client and Jersey client** — calls made with `java.net.http` and with the Jersey client are not analysed; the JDK client needs no extra library (source: 0.5.0, postponed from the 0.5.0 request).
- **HttpClient async API and HttpClient 4** — the asynchronous API of Apache HttpClient 5 and the HttpClient 4 library are not analysed (source: 0.5.0, postponed from the 0.5.0 request, ADR-144).
- **Spring Boot 4 with Camel 4.19 and later** — the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line; verify the Camel analysis on Spring Boot 4, which Camel 4.19 and later need together with JDK 21 for the starter (source: 0.5.0, known limitation, ADR-148).
- **Editing in the web page** — the web page is read-only for contract definitions (source: 0.0.1, out of scope).
- **Pagination of the lists** — the REST API list responses and the user and team lists of the configuration page are not paged, which would matter for large catalogues (source: 0.0.1 and 0.1.0, known limitation).
- **Accounts cannot be deleted** — an account can only be disabled, so the user list only grows (source: 0.1.0, business future work).
- **Retention of verification runs** — verification runs are kept without limit, so the database grows; a retention rule would bound it (source: 0.0.1, known limitation).
- **Automatic fault detection** — faults are set by a person or a tool; detecting failures automatically would remove that work (source: 0.2.0, out of scope).
- **Fault notifications by e-mail or push** — notifications show on the map and through the API and MCP only (source: 0.2.0, out of scope).
- **Fault notifications beyond direct callers** — notifications reach direct callers and direct dependencies only, not the whole chain (source: 0.2.0, out of scope).
- **Effects of faults on verification** — faults do not fail builds, change verification results or block deployments; a later version could decide otherwise (source: 0.2.0, out of scope).
- **Map size** — the interaction map is not aimed at thousands of services; filtering or paging the map would be needed for very large catalogues (source: 0.2.0, known limitation).
- **Alias limit** — an alias is limited to 100 characters, and an alias equal to the service own name is accepted; a stricter rule would be clearer (source: 0.2.0, known limitation).
- **Set-up failure reason** — the set-up page does not show why a saved database failed to connect; the reason is only in the terminal log (source: 0.2.0, known limitation).
- **Outage declaration over MCP** — a service that goes down declares it through the REST endpoint only; an MCP operation would let assistants and tools declare it too (source: 0.3.0, postponed in the business scope).
- **Moving data between database engines** — changing the engine or the database does not move existing data; a migration would let an operator switch engines without losing the history (source: 0.3.0, out of scope).
- **Retention of the audit history** — the audit history (outages, broken contracts and, since 0.4.1, configuration changes) is kept without a time limit and cannot be deleted; a retention rule would bound it. Owner decision: yes (retention rule and who may delete). (source: 0.3.0 and 0.4.1, business assumption and audit review)
- **Redis cluster** — 0.3.0 supports a single Redis server only; cluster support would need its own key layout and client set-up (source: 0.3.0, known limitation).
- **Billing mode for DynamoDB** — DynamoDB tables use on-demand billing, so the cost of each request falls on the owner's AWS account; a choice of billing mode would let the owner control it (source: 0.3.0, architecture decision).
- **Outage reports by monitoring tools** — a provider's outage needs a token whose scope covers that provider, so the provider's own team reports it; a shared reporting token for monitoring tools would need a new scope (source: 0.3.0, architecture security).


- **Translations of the project page** — the project page is in English only; a translation would need a copy of each page per language (source: 0.6.0, postponed from the 0.6.0 request).

## Performance
- **Splash picture size** — the splash picture adds 1.2 MB to the binary and to the container image; a lossless recompression would reduce it (source: 0.6.0, postponed in the architecture decisions).
- **Analysis time and jar size at release** — measure the analysis time of a project and the size of the Maven plugin jar, with the Camel, Apache HttpClient 5 and Retrofit libraries, at each release (source: 0.5.0, quality measure).

- **Cassandra core partition growth** — the `core` partition holds the verification results and the outage history and is never purged, so it grows with use; a purge rule or a split of the partition would bound it. Owner decision: yes (retention rule). (source: 0.4.0, known limitation).
- **Contention on the shared records** — with 50 simultaneous writers DynamoDB Local reached a p95 of about 4 s and 798 retries, caused by the shared meta record (REQ-115, measured); a layout with fewer shared records would cut the retries. Owner decision: yes (whether to change the layout). (source: 0.4.1, measurement of REQ-115)
- **DynamoDB limits** — a transaction holds at most 100 actions, and `meta/names` keeps all the names in one item of 400 KB (about 3 000 long names); both limits are unverified against AWS, and a larger catalogue would need another layout. Owner decision: no. (source: 0.4.0, architecture risk).
- **Key-value backfill alignment** — former grants go to the team with the first name in byte order on key-value engines, but to the team with the lowest id on SQL engines; one rule would make the upgrade the same on every engine. Owner decision: yes (which rule to keep). (source: 0.4.0, deviation as built).

## Verification
- **Camel default HTTP method** — a Camel call with no `httpMethod` and no method header is taken as `POST` when its route has a body and as `GET` otherwise; confirm this against real camel-http calls, and correct the analysis if it differs (source: 0.5.0, assumption, see [usage limitations](usage-limitations.md)).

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

- **Container build context** — the Dockerfile and `.dockerignore` must include the splash picture, the changelog and the release notes, or the image build misses them (source: 0.6.0, architecture).
- **Release notes before the tag** — the release clean-up must not empty the splash picture source, and the release notes folder must exist before the tag is created (source: 0.6.0, architecture).

- **First registry push** — the publication to the GitHub Container Registry and the package visibility are unproven until the first `v*` tag; if the push is refused, REQ-042 reopens (source: 0.1.0, code).
- **Other container registries** — 0.1.0 publishes the image to the GitHub Container Registry only; Docker Hub or another registry would reach other users (source: 0.1.0, business future work).
- **Multi-architecture container images** — REQ-041 and REQ-042 do not state the processor architectures; images for several architectures would run on more hosts (source: 0.1.0, business future work).
- **Split the first version into batches** — the first version covers the broker, the six HTTP libraries, the two-way checks, the web page and team tokens, which is a high delivery risk; the batches are set at the release (source: 0.0.1, risk).
- **Double-click start per platform** — the double-click start depends on each operating system and needs its own packaging and checks (source: 0.2.0, business future work).
- **Maven Central set-up** — before the first publishing release the owner must add the namespace TXT record in the Sonatype Central Portal and set the repository secrets `CENTRAL_USERNAME` and `CENTRAL_PASSWORD` (portal token), and `GPG_PRIVATE_KEY` and `GPG_PASSPHRASE` ; the publishing job and the example CI job have never run, and a version published to Maven Central cannot be changed or deleted (source: 0.2.0, business and architecture future work; known limitation).
- **Signed and notarised macOS app** — the macOS executables are not signed or notarised, and a signed app needs an Apple Developer membership; a signed app would open without the Gatekeeper steps (source: 0.2.0, architecture decision).
- **Windows SmartScreen warning** — the Windows executable is not signed, so SmartScreen warns on first start (source: 0.2.0, architecture known limitation).

- **Cargo features per database engine** — the drivers of all engines are built into the executable; cargo features would let a build include only the engines it needs, reducing size and build time (source: 0.3.0, architecture risk).
- **One TLS crypto provider** — the build links two rustls crypto providers; using one would simplify the dependency tree (source: 0.3.0, architecture).
- **macOS and Windows builds with the new dependencies** — the macOS and Windows executables have not been compiled with the new database drivers yet (source: 0.3.0, open item).

- **Picture sources in the repository** — `assets/images/` holds the splash and project page pictures and is not committed yet; committing it lets the build and the page use their sources (source: 0.6.0, repository state).
- **Full Docker image build** — the full image build was not run for 0.6.0; check it at the first release, and make sure the image build finds `releases/*/RELEASE_NOTES.md` in the tagged source (source: 0.6.0, not run).
- **Project page libraries and timeline** — the libraries table and the timeline of the project page are written by hand at each release; a small generator script, reading the POMs, `Cargo.toml` and the changelog, would remove that work (source: 0.6.0, release work).

## Security

- **Friendlier renewal for an expired authority** — when the certificate authority has expired, `certificate --force` makes a new one and every client must take the new `ca.crt`; a clearer message or a renewal that keeps the clients' file would ease it (source: 0.6.1, known limitation).

- **Owner settings on GitHub** — the project page in `github_page/` is published only after the owner sets the GitHub Pages source to GitHub Actions in the repository settings, and the issue forms need issues enabled; these are owner tasks outside the repository (source: 0.6.0, owner task).
- **Private vulnerability reporting** — the security policy points to GitHub private vulnerability reporting, which the owner must enable in the repository settings; this is an owner task outside the repository (source: 0.6.0, owner task).
- **E-mail confirmation of registration** — accounts are created without proof of an e-mail address; a confirmation step would limit fake accounts (source: 0.1.0, business future work).
- **Two-factor sign-in** — the sign-in uses a password only; a second factor would protect the configuration page (source: 0.1.0, business future work).
- **Password policy beyond length** — 0.1.0 requires at least 12 characters; complexity or breach checks would strengthen passwords (source: 0.1.0, business future work).
- **Automatic certificate issuance** — the broker uses the certificate and key the operator provides; issuing them itself would remove the manual renewal (source: 0.1.0, architecture decision).
- **OCSP stapling** — the broker does not send certificate status responses to clients; stapling would speed the revocation check (source: 0.1.0, known limitation).
- **Dependency advisory and licence check in CI** — the check of REQ-088 fails the build on a high or critical advisory, or on a licence outside the accepted list; its CI job has never run. Owner decision: no. (source: 0.4.1, planned REQ-088)
- **Per-client rate limit** — the broker does not limit the request rate of each client yet (source: 0.0.1, architecture).
- **Database password protection** — the database password is stored in a local settings file protected only by file permissions; the operating system's secret store would be safer (source: 0.2.0, business future work).
- **Set-up token off the command line** — while the set-up runs, the launch address with its token is visible in the process list to other local users, and the token is visible in the browser opener arguments; REQ-089 (planned) would pass it another way. Owner decision: yes (how the token is passed). (source: 0.2.0, known limitation; 0.4.1 REQ-089)
- **Trusted proxy for the registration limit** — clients behind one proxy or NAT share one registration bucket of 10 per hour; a setting for the trusted proxy addresses would count each client on its own (source: 0.4.1, known limitation).
- **Command-line certificate reload** — the certificate reload is an administrator action on the configuration page only; a command-line reload (REQ-091, planned) needs a control channel to the running listener. Owner decision: yes (add the channel, or keep the page only). (source: 0.4.1, postponed from the REQ-091 request)
- **Cassandra private certificate authority** — Cassandra trusts only the operating system's root certificates, so a private certificate authority cannot secure its connections (source: 0.4.1, known limitation).

- **DynamoDB endpoint over plain HTTP** — confirm that an endpoint URL typed in the set-up form follows the plain-HTTP rule as intended (source: 0.3.0, open item).

- **Login lock that cannot lock out an administrator** — the 15-minute sign-in lock can be triggered for any account, administrators included; a limit per address or an unlock by another administrator would avoid the lock-out. Owner decision: yes (lock design). (source: 0.4.1, known limitation)

- **Yanked crate versions in Cargo.lock** — `sha2` and `pin-project-lite` are locked to versions yanked from crates.io, which `cargo deny` reports; moving them to current versions clears the warning. (source: 0.4.1, known limitation)

- **MCP host check for new host names** — the host check of the MCP endpoint was not extended to the host names accepted on the configuration page; the effect is not verified. (source: 0.4.1, open item)
- **Certificate form on the configuration page** — the local certificate is made only by the broker command (REQ-146); a form on the configuration page would let an administrator create or upload a certificate and key without the command line (source: 0.6.1, business future work).
- **Trusted certificates** — the Maven plugin and the examples trust one certificate, given as `caCertificate` (REQ-105); a list of trusted certificates would let one client reach several brokers (source: 0.6.1, business future work).
- **Mutual TLS for pipelines** — the broker and the pipelines would authenticate each other with client certificates, in addition to the team write token (source: 0.6.1, business future work).

- **Safari and Secure cookie over plain 127.0.0.1** — verify that Safari accepts a Secure cookie over plain HTTP on `127.0.0.1`; if it refuses, the sign-in cookie rule of REQ-045 and REQ-123 needs a decision (source: 0.6.1, assumption to verify).
- **Browser acceptance of the self-signed CA certificate** — verify that Chrome, Firefox and Safari accept the self-signed certificate flagged as a CA; fallback is a separate CA and leaf certificate, which rewrites REQ-146 (source: 0.6.1, assumption to verify).
- **Windows key permissions** — owner-only permissions of the certificate key are not enforced on Windows; the default ACL is assumed to protect it (source: 0.6.1, known limitation).
- **Handshake and throughput measurements** — the HTTPS handshake and throughput figures are assumptions until `tests/measure.rs` runs at release (source: 0.6.1, assumption).

## Quality

- **Flaky account test** — the test `accounts::the_initial_administrator_must_change_its_password_first` failed once in a run and passed on the rerun; make it deterministic (source: 0.6.1, test run).
- **Compact the architecture design notes at release** — the architecture design notes, about 530 lines, are compacted at release (source: 0.6.0, architecture).

- **Response fields for HttpClient 5 and Camel calls** — the response type of these calls is not recorded, so a breaking change of a response field used by a consumer is not detected for them, the same limit as OkHttp (source: 0.5.0, known limitation, ADR-143 and ADR-144).
- **Advisory gate by severity** — the RustSec advisory check of REQ-088 fails on every vulnerability advisory, because RustSec entries do not always carry a severity; a rule by advisory class would let known low-impact entries pass (source: 0.4.1, known limitation).
- **Confirm the first CI run on 0.1.1** — the Google mirror and the Maven cache changes are unproven until the first CI run after 0.1.1 is green; check the logs and the mirror use (source: 0.1.1, CI fix).
- **Lint the workflow file** — `actionlint` is not run on `.github/workflows/build.yml` (REQ-108, planned), so a broken workflow is found only when it runs; adding it to the checks would catch that earlier. (source: 0.1.1, CI review; 0.4.1 REQ-108)
- **Browser checks cover Firefox only** — the CI run of the pages (REQ-110) uses headless Firefox; Safari and Chromium are not checked, and the client-side filter logic of the map and the API page has no JavaScript test runner. Owner decision: no. (source: 0.4.1, known limitation; 0.1.0 and 0.2.0 architecture quality)
- **Safari and Chromium checks** — Safari may refuse the Secure session cookie on plain loopback HTTP, so sign-in may fail there, and Chromium is not checked on it; test both browsers and document the result. Owner decision: no. (source: 0.1.0 and 0.4.0, architecture risk).
- **Check on a Mac and in browsers before release** — check by hand that Finder opens the macOS executable and that the release notes give the Gatekeeper allow step, that Safari, Chrome and Firefox accept the launcher certificate after the warning, and that the set-up, configuration and map pages work in a browser (source: 0.2.0, architecture risk and manual checks).
- **Docker for the Rust coverage gate** — the Rust tests of the database engines run against PostgreSQL, MySQL, Cassandra, DynamoDB Local and Redis containers, so the coverage gate needs Docker on the machine (source: 0.3.0, architecture quality).
- **Licence and advisory check of the new dependencies** — the dependency trees of the new database drivers are checked for licences by hand; an automated licence and advisory check would keep it current (source: 0.3.0, architecture security).
- **Automated check of the README steps** — the usage steps of the README are not run by continuous integration; a copy-paste check would catch a stale step (source: 0.5.0, postponed from the 0.5.0 request).
- **Clean-machine run of the README steps** — the Docker MySQL 8 steps, the certificate command, the HTTPS start, the sign-in, the team token, the POM and `mvn install` of the README, and `scripts/example-run.sh`, have not been run on a clean machine with a real MySQL server yet; run them and record the result (source: 0.5.0 and 0.6.1, assumption).
- **Size and build time at release** — measure the container image size, the executable size and the build time at each release, since the new database drivers add weight (source: 0.3.0, architecture risk).

- **Real AWS DynamoDB and multi-node Cassandra** — not tested yet against the real AWS DynamoDB service or a Cassandra cluster of several nodes; the TLS tests of MySQL, Redis and Cassandra run against containers (REQ-112), and TLS conformance tests are not done. Owner decision: no. (source: 0.3.0 and 0.4.0, architecture quality)

- **Browser specs not run** — `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` are written but were not run for 0.6.0; run them in the browser check before the release (source: 0.6.0, not run).
- **Flaky Cassandra conformance test** — the Cassandra "concurrent replacements" test is flaky under load; make it deterministic or give it its own load bound (source: 0.6.0, test run).
