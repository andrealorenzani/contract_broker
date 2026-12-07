# Roadmap

Ideas for future versions, in priority order. Each item names the version it comes from. The order follows value and urgency: what protects the stored contracts and who can change them comes first, then data and robustness, then the checks that teams use, then features, then packaging and quality. The versions and batches that group these items are in [roadmap tasks](roadmap_tasks.md). Items the project accepts as they are are in [accepted limitations](#accepted-limitations); items the owner does not want are in [not planned](#not-planned).

## 1. Security (first)

Reason: a leaked token, an unprotected sign-in or a weak certificate lets the wrong people change the contracts; these are the most urgent for operators.

- **Dependency advisory and licence check in CI** — REQ-088 (planned): the CI job is in the workflow but has never run; it fails on any known advisory of a Rust or Java dependency and on any licence outside the accepted list. (source: 0.4.1, planned REQ-088).
- **Yanked crate versions in Cargo.lock** — `sha2` and `pin-project-lite` are locked to versions yanked from crates.io, which `cargo deny` reports; moving them to current versions clears the warning. (source: 0.4.1, known limitation).
- **Advisory gate by advisory class** — the check of REQ-088 fails on every advisory, because RustSec entries do not always carry a severity; a rule by class would let known low-impact entries pass. Owner decision: yes (which classes block). (source: 0.4.1, known limitation).
- **Command-line certificate reload** — REQ-091 (configuration page only in 1.0.1): the certificate is reloaded from its files without a restart on the configuration page; the command line is an exception to the parity of REQ-050 and needs a control channel to the running listener. Owner decision: yes (add the channel, or keep the page only). (source: 0.4.1, postponed from the REQ-091 request).
- **Mutual TLS for pipelines** — the broker and the pipelines would authenticate each other with client certificates, in addition to the team write token. (source: 0.6.1, business future work; 0.1.0, known limitation: no client certificates).
- **OCSP stapling** — the broker does not send certificate status responses to clients; stapling would speed the revocation check. (source: 0.1.0, known limitation).
- **Automatic certificate issuance** — the broker uses the certificate and key the operator provides; issuing them itself would remove the manual renewal. (source: 0.1.0, architecture decision).
- **Cassandra private certificate authority** — Cassandra trusts only the operating system's root certificates, so a private certificate authority cannot secure its connections. (source: 0.4.1, known limitation; 0.3.0).
- **Database password protection** — the database password is kept in the local settings file, protected only by file permissions; the operating system's secret store would be safer. Owner decision: yes (which store). (source: 0.2.0, business future work).
- **Sign-in for REST reads** — reads of the REST API need no account, so an untrusted account can read everything it shows; requiring an account would close the gap. Owner decision: yes (reads stay open by the 0.4.0 decision until the owner changes it). (source: 0.1.0, business decision).
- **Two-factor sign-in** — the sign-in uses a password only; a second factor would protect the configuration page. Owner decision: yes. (source: 0.1.0, business future work).
- **Password policy beyond length** — only a length rule (at least 12 characters); complexity or breach checks would strengthen passwords. Owner decision: yes. (source: 0.1.0, business future work).
- **E-mail confirmation of registration** — accounts are created without proof of an e-mail address; a confirmation step would limit fake accounts. Owner decision: yes. (source: 0.1.0, business future work).
- **Per-client rate limit** — the broker does not limit the request rate of each client yet. (source: 0.0.1, architecture).
- **MCP host check for new host names** — the host check of the MCP endpoint was not extended to the host names accepted on the configuration page; the effect is not verified. (source: 0.4.1, open item).
- **DynamoDB endpoint over plain HTTP** — confirm that an endpoint URL typed in the set-up form follows the plain-HTTP rule as intended. (source: 0.3.0, open item).
- **Sign-in lock behind a shared proxy** — an address that is not in the trusted proxy list is seen as one address, so 5 failed sign-ins from any client behind it lock all of them for 15 minutes; the page states this. Accepted for 1.0.1. (source: 1.0.1, accepted risk of REQ-155)
- **Owner settings on GitHub** — the project page is published only after the owner sets the GitHub Pages source to GitHub Actions, and private vulnerability reporting must be enabled; both are owner tasks outside the repository. (source: 0.6.0, owner task).

## 2. Data and robustness

Reason: the stored history and the database must stay correct and bounded as use grows, and the broker must not refuse valid setups.

- **Retention of the audit history** — outages, broken contracts and configuration changes are kept without a time limit and cannot be deleted; a retention rule would bound them. Owner decision: yes (retention rule and who may delete). (source: 0.3.0 and 0.4.1).
- **Archive never deleted** — the broken-contract archive of a removed team keeps its findings with no time limit and no way to edit or delete them. Owner decision: yes (retention rule and who may delete). (source: 0.4.0, known limitation).
- **Cassandra core partition growth** — the `core` partition holds the verification results and the outage history and is never purged; a purge rule or a split would bound it. Owner decision: yes (retention rule). (source: 0.4.0, known limitation).
- **Retention of verification runs** — verification runs are kept without limit, so the database grows; a retention rule would bound it. Owner decision: yes (retention rule). (source: 0.0.1, known limitation).
- **Fault start and end times** — faults keep only the current state, with no history of when a fault started or ended. Owner decision: yes (whether to keep the times). (source: 0.2.0, known limitation).
- **Contention on the shared records** — with 50 simultaneous writers DynamoDB Local reached a p95 of about 4 s and 798 retries, caused by the shared meta record (REQ-115, measured); a layout with fewer shared records would cut the retries. Owner decision: yes (whether to change the layout). (source: 0.4.1, measurement of REQ-115).
- **DynamoDB billing mode** — DynamoDB tables use on-demand billing, so the cost of each request falls on the owner's AWS account; a choice of billing mode would let the owner control it. Owner decision: yes. (source: 0.3.0, architecture decision).
- **Key-value backfill alignment** — former grants go to the team with the first name in byte order on key-value engines, but to the team with the lowest id on SQL engines; one rule would make the upgrade the same on every engine. Owner decision: yes (which rule to keep). (source: 0.4.0, deviation as built).
- **Moving data between database engines** — changing the engine or the database does not move existing data; a migration would let an operator switch engines without losing the history. (source: 0.3.0, out of scope).
- **Redis cluster** — 0.3.0 supports a single Redis server only; cluster support would need its own key layout and client set-up. (source: 0.3.0, known limitation).
- **Map size** — the interaction map is not aimed at thousands of services; filtering or paging the map would be needed for very large catalogues. (source: 0.2.0, known limitation).
- **Pagination of the lists** — the REST API list responses and the user and team lists of the configuration page are not paged, which would matter for large catalogues. (source: 0.0.1 and 0.1.0, known limitation).
- **Competing writes on Cassandra** — several broker instances on one Cassandra cluster can still time out on competing lightweight transactions; each broker now serialises its own writes, not those of the other instances. (source: 1.0.1, known limitation)

## 3. Verification and analysis

Reason: the checks are the product's main value for teams; each gap is a missed break or a false report.

- **Camel default HTTP method** — a Camel call with no `httpMethod` and no method header is taken as `POST` when its route has a body and as `GET` otherwise; confirm this against real camel-http calls and correct the analysis if it differs. (source: 0.5.0, assumption).
- **Other Camel components** — only `camel-http` is analysed. (source: 0.5.0, postponed from the 0.5.0 request).
- **Camel 3 with Spring Boot 2.x** — Camel 3 inside a Spring Boot 2.x project is postponed and stays refused with a clear message (REQ-130). Standalone Camel 3 is planned in REQ-162 for 1.0.1. (source: 1.0.1, postponed from the REQ-162 request).
- **Spring Boot 4 with Camel 4.19 and later** — the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line; Camel 4.19 and later need Spring Boot 4 and JDK 21 for the starter, and Spring Boot 4 is checked on a fixture project only. (source: 0.5.0, known limitation, ADR-148; 0.4.1 fixture).
- **JDK HTTP client and Jersey client** — calls made with `java.net.http` and with the Jersey client are not analysed; the JDK client needs no extra library. (source: 0.5.0, postponed from the 0.5.0 request).
- **HttpClient async API and HttpClient 4** — the asynchronous API of Apache HttpClient 5 and the HttpClient 4 library are not analysed. (source: 0.5.0, ADR-144).
- **Response fields for HttpClient 5 and Camel calls** — the response type of these calls is not recorded, so a breaking change of a response field is not detected for them, the same limit as OkHttp. (source: 0.5.0, known limitation, ADR-143 and ADR-144).
- **Shallow constant propagation** — constant propagation stops at depth 3, so some real URL constructions are reported as unresolved; measure the unresolved calls on a real project before deepening it. (source: 0.0.1, architecture risk).
- **Calls computed only at runtime** — calls whose target is known only at runtime are reported as unresolved; a better way to resolve them would reduce the unresolved findings. (source: 0.0.1, known limitation).
- **Path parameters matched by position** — path template parameters are compared by position, not by name; the user documentation states it until names are compared. (source: 0.0.1, known limitation).
- **Strict defaults for many external providers** — teams with many external providers may be blocked until each is declared or given a Swagger file; a bulk declaration would ease the first adoption. (source: 0.0.1, known limitation).
- **External providers without a declared file** — an external provider with no file in the POM is validated only if the broker holds a file for that service and exact version. (source: 0.0.1, known limitation).
- **Verify reads only declared files** — `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files. (source: 0.0.1, known limitation).
- **Meta-annotations and interface dispatch** — annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes. (source: 0.0.1, known limitation).
- **Typed bodies for OkHttp and WebClient** — request and response bodies of OkHttp and WebClient BodyInserters are untyped, so they are not compared. (source: 0.0.1, known limitation).
- **Configuration properties of list and map type** — list and map properties, and `@ConfigurationProperties` on `@Bean` methods, are not read. (source: 0.0.1, known limitation).
- **Breaking-change comparison scope** — enum values, nullability, cookies and non-JSON content are not compared yet. (source: 0.0.1, known limitation).
- **Kotlin metadata by version** — suspend return types and nullability are read from the Kotlin metadata and are tested with the Kotlin 2.x fixture only; other Kotlin versions need their own checks. (source: 1.0.1, risk of REQ-165) (planned for 1.0.1, REQ-165) — Kotlin projects are not tested. (source: 0.0.1, known limitation).
- **Spring Boot 2.x support** — projects on Spring Boot 2.x are refused today. (source: 0.0.1, out of scope).
- **Broker-side Swagger 2.0 conversion** — only the Maven plugin converts Swagger 2.0 files; the broker could convert them too. (source: 0.0.1, postponed in the architecture decisions).
- **Other protocols** — gRPC, GraphQL and messaging contracts are not checked. (source: 0.0.1, out of scope).
- **Runtime or replay verification** — checks that run the application or replay traffic would catch what static analysis misses. (source: 0.0.1, out of scope).
- **Outage reports by monitoring tools** — a provider's outage needs a token whose scope covers that provider; a shared reporting token for monitoring tools would need a new scope. (source: 0.3.0, architecture security).
- **Automatic fault detection** — faults are set by a person or a tool; detecting failures automatically would remove that work. (source: 0.2.0, out of scope).
- **Fault notifications by e-mail or push** — notifications show on the map and through the API and MCP only. (source: 0.2.0, out of scope).
- **Fault notifications beyond direct callers** — notifications reach direct callers and direct dependencies only, not the whole chain. (source: 0.2.0, out of scope).
- **Effects of faults on verification** — faults do not fail builds, change verification results or block deployments; a later version could decide otherwise. (source: 0.2.0, out of scope).
- **Alias limit** — an alias is limited to 100 characters, and an alias equal to the service's own name is accepted; a stricter rule would be clearer. (source: 0.2.0, known limitation).

## 4. Features and usability

Reason: they make the broker easier to run and to read for large teams; none is urgent.

- **Delete a single service and self-move by writers** — a writer cannot yet delete one service or move one to another team; an administrator moves services with `admin service assign` or the configuration page. Owner decision: yes (who may move or delete a service, and whether a service may move to the team that owns it). (source: 0.4.0, postponed from the 0.4.0 request).
- **Map folding for crowded maps** — a large map wrapped per team can become hard to read; folding groups or services would keep it usable. (source: 0.4.0, postponed from the 0.4.0 request).
- **Commas in caCertificate paths** — the trusted certificate list is comma-separated, so a path with a comma is not supported; an XML list is the future form if asked. (source: 1.0.1, known limitation of REQ-154)
- **Favicon** — the web pages have no favicon, so browsers show a generic icon. Owner decision: yes (the icon design). (source: 0.4.0, open item).
- **Custom roles** — the four roles (`untrusted`, `reader`, `writer`, `admin`) are fixed; roles built from a list of rights would fit other organisations. (source: 0.1.0, business decision).
- **Accounts cannot be deleted** — an account can only be disabled, so the user list only grows. (source: 0.1.0, business future work).
- **Single sign-on** — accounts are local to the broker and their passwords are set by hand; an external identity provider would remove that work. (source: 0.0.1, postponed in the business scope).
- **Translations of the project page** — the project page is in English only; a translation needs a copy of each page per language. (source: 0.6.0, postponed from the 0.6.0 request).
- **Editing in the web page** — the web page is read-only for contract definitions. (source: 0.0.1, out of scope).

## 5. Packaging and delivery

Reason: the downloads and the container image must work on the machines users have; each item below is a step before the first wide use.

- **Gradle Plugin Portal** — the Gradle plugin is published to Maven Central only (owner decision for 1.0.1); the Plugin Portal would let the plugins block resolve without a repository line. Later. (source: 1.0.1, ADR-197)
- **Docker Desktop key rule review** — in the container the key-file check accepts a key whose owner differs from the broker process, the host keeps the owner-only rule; this is a judgment, so check it on Docker Desktop and review it with the first reports. (source: 1.0.1, ADR-185)
- **First registry push** — the publication to the GitHub Container Registry and the package visibility are unproven until the first `v*` tag; if the push is refused, REQ-042 reopens. (source: 0.1.0, code).
- **Full Docker image build** — the full image build was not run for 0.6.0; check it at the first release, and make sure the image build finds `releases/*/RELEASE_NOTES.md` in the tagged source. (source: 0.6.0, not run).
- **Container build context** — the Dockerfile and `.dockerignore` must include the splash picture, the changelog and the release notes, or the image build misses them. (source: 0.6.0, architecture).
- **Release notes before the tag** — the release clean-up must not empty the splash picture source, and the release notes folder must exist before the tag is created. (source: 0.6.0, architecture).
- **Multi-architecture container images** — the container image is built for `linux/amd64` only; images for several architectures would run on more hosts (REQ-041 and REQ-042 do not state the architectures). (source: 0.1.0, business future work; known limitation).
- **Other container registries** — 0.1.0 publishes the image to the GitHub Container Registry only; Docker Hub or another registry would reach other users. (source: 0.1.0, business future work).
- **Maven Central set-up** — before the first publishing release the owner must add the namespace TXT record in the Sonatype Central Portal and set the repository secrets `CENTRAL_USERNAME`, `CENTRAL_PASSWORD`, `GPG_PRIVATE_KEY` and `GPG_PASSPHRASE`; the publishing job and the example CI job have never run, and a version published to Maven Central cannot be changed or deleted. (source: 0.2.0, business and architecture future work).
- **Signed and notarised macOS app** — the macOS executables are not signed or notarised; a signed app needs an Apple Developer membership and would open without the Gatekeeper steps. (source: 0.2.0, architecture decision).
- **Windows SmartScreen warning** — the Windows executable is not signed, so SmartScreen warns on first start. (source: 0.2.0, known limitation).
- **Double-click start per platform** — the double-click start depends on each operating system and needs its own packaging and checks. (source: 0.2.0, business future work).
- **macOS and Windows builds with the new dependencies** — the macOS and Windows executables have not been compiled with the new database drivers yet. (source: 0.3.0, open item).
- **Cargo features per database engine** — the drivers of all engines are built into the executable; cargo features would let a build include only the engines it needs. (source: 0.3.0, architecture risk).
- **One TLS crypto provider** — the build links two rustls crypto providers; using one would simplify the dependency tree. (source: 0.3.0, architecture).
- **Size and build time at release** — measure the container image size, the executable size and the build time at each release, since the new database drivers add weight. (source: 0.3.0, architecture risk).
- **Picture sources in the repository** — `assets/images/` holds the splash and project page pictures and is not committed yet; committing it lets the build and the page use their sources. (source: 0.6.0, repository state).
- **Project page libraries and timeline** — the libraries table and the timeline are written by hand at each release; a small generator script, reading the POMs, `Cargo.toml` and the changelog, would remove that work. (source: 0.6.0, release work).
- **Gradle example project** — there is no Gradle example project, as the Maven examples have; the Gradle tasks are not hooked into `check` or `build`, so a Gradle build does not run the contract checks by itself. (source: 1.0.1, known limitation)

## 6. Quality and tests

Reason: the checks that prove the product works on a clean machine and in real browsers, and the tests that must be deterministic.

- **Set-up page in browsers** — check by hand that the browsers accept the local redirect page that opens the set-up address (REQ-089, ADR-187); the page is a file address and has not been tried in a browser. (source: 1.0.1, ADR-187)
- **Windows job for key-permission tests** — the Windows key rules (REQ-150) are tested in a CI job on a Windows runner; the Windows key permission tests run only in CI and have never been executed; check that the job runs green. (source: 1.0.1, build plan)
- **Gradle 9 run** — Gradle 9 is checked through the TestKit tests only, not through the Gradle API jar; run a real Gradle 9 build before it is recommended. (source: 1.0.1, risk of REQ-164)
- **Clean-machine run of the README steps** — the Docker MySQL 8 steps, the certificate command, the HTTPS start, the sign-in, the team token, the POM and `mvn install`, and `scripts/example-run.sh` have not been run on a clean machine with a real MySQL server; run them and record the result. (source: 0.5.0 and 0.6.1, assumption).
- **Automated check of the README steps** — the usage steps are not run by continuous integration; a copy-paste check would catch a stale step. (source: 0.5.0, postponed from the 0.5.0 request).
- **Safari Secure cookie over plain 127.0.0.1** — verify that Safari accepts a Secure cookie over plain HTTP on `127.0.0.1`; if it refuses, the sign-in cookie rule of REQ-045 and REQ-123 needs a decision. (source: 0.6.1, assumption to verify).
- **Browser acceptance of the self-signed CA certificate** — verify that Chrome, Firefox and Safari accept the self-signed certificate flagged as a CA; the fallback is a separate CA and leaf certificate, which rewrites REQ-146. (source: 0.6.1, assumption to verify).
- **Check by hand on a Mac and in browsers** — Finder opens the macOS executable and the release notes give the Gatekeeper allow step; Safari, Chrome and Firefox accept the launcher certificate after the warning; the set-up, configuration and map pages work in a browser. (source: 0.2.0, architecture risk and manual checks).
- **Browser specs not run** — `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` are written but were not run for 0.6.0; run them before the next release. (source: 0.6.0, not run).
- **Lint the workflow file** — `actionlint` is not run on `.github/workflows/build.yml` (REQ-108, planned), so a broken workflow is found only when it runs. (source: 0.1.1, CI review; 0.4.1 REQ-108).
- **Confirm the first CI run after 0.1.1** — the Google mirror and the Maven cache changes are unproven until the first CI run is green; check the logs and the mirror use. (source: 0.1.1, CI fix).
- **Flaky account test** — the test `accounts::the_initial_administrator_must_change_its_password_first` failed once and passed on the rerun; make it deterministic. (source: 0.6.1, test run).
- **Flaky Cassandra conformance test** — the "concurrent replacements" test is flaky under load; make it deterministic or give it its own load bound. (source: 0.6.0, test run).
- **Handshake and throughput measurements** — the HTTPS handshake and throughput figures are assumptions until `tests/measure.rs` runs at release. (source: 0.6.1, assumption).
- **Analysis time and jar size at release** — measure the analysis time of a project and the size of the Maven plugin jar, with the Camel, Apache HttpClient 5 and Retrofit libraries, at each release. (source: 0.5.0, quality measure).
- **Splash picture size** — the splash picture adds 1.2 MB to the binary and to the container image; a lossless recompression would reduce it. (source: 0.6.0, postponed in the architecture decisions).
- **Docker for the Rust coverage gate** — the Rust tests of the database engines run against containers, so the coverage gate needs Docker on the machine. (source: 0.3.0, architecture quality).
- **Licence and advisory check of the new dependencies** — checked by hand until REQ-088 runs in continuous integration. (source: 0.3.0, architecture security).
- **Compact the architecture design notes at release** — the design notes, about 530 lines, are compacted at each release. (source: 0.6.0, architecture).
- **Java coverage after contract-runner** — Java line coverage fell from 93.0% to 88.0% mainly because contract-runner is exercised by the tests of other modules; an aggregate JaCoCo report over all modules would give the true figure. (source: 1.0.1, coverage measurement)
- **Snap and Flatpak browsers** — a browser installed as a Snap or Flatpak package may not open `setup-open.html` in the hidden settings folder; check the set-up page with those browsers. (source: 1.0.1, known limitation)

## Accepted limitations

Reason: the owner accepted these, or they follow from the design; no roadmap item is planned. Each one is also stated in the human documents.

- **Stored data is not encrypted by the broker** — the SQLite file, the Redis and Cassandra servers and the DynamoDB tables are encrypted, if at all, by the operator, who runs and backs up each database server (0.3.0, design).
- **Memory store keeps nothing across a restart** — it serves trials and tests (0.3.0, design).
- **Unencrypted database opt-out** — an operator may send the database data unencrypted; the broker writes a warning at each start while it is set (REQ-086, 0.3.0).
- **TLS 1.3 only** — TLS 1.2 clients are refused (REQ-111, 0.1.0); HSTS keeps browsers on HTTPS for a year after the last HTTPS response (0.1.0).
- **Plain HTTP on `127.0.0.1`** — passwords, session cookies and tokens travel unencrypted on that machine, so other programs of that machine can read them; this is the one risk the owner accepted (0.6.1, REQ-138, REQ-123).
- **Plain connections from another machine are refused**, and a reverse proxy works only when its host name is listed (REQ-093, REQ-147, 0.6.1).
- **Initial administrator public until changed** — the account `admin` with password `password` is open to whoever reaches the broker first, until its password is changed; accepted by the owner (0.1.0, REQ-038).
- **Registration reveals taken names** — registration answers 409 for a taken name, because a name must be unique (0.1.0, REQ-072).
- **Configuration changes apply at once, without review** — each change is recorded in the history (REQ-090); most settings need a restart, which the page states (0.1.0, 0.2.0).
- **One owner per service** — a second team cannot publish under the same service name (REQ-072, design).
- **Leaked team token** — it writes for its team's services until an administrator revokes it (0.0.1, design).
- **Removing a team removes its services** — the archive and the histories stay; services return only when another team registers them again (REQ-081, owner decision 0.4.0).
- **Splash shown once per origin** — the splash is remembered per browser and per origin (scheme, host and port), so each listener shows it once (0.6.0, architecture decision).
- **Reads open without an account** — see the security item "Sign-in for REST reads" for the open decision (0.4.0, owner answer Q1).

## Not planned

Reason: the owner decided not to do these now (owner decision: no); each one can be reopened by the owner.

- **Browser checks in Safari and Chromium** — the page checks run in headless Firefox only; Safari may refuse the Secure session cookie on plain loopback HTTP, and Chromium is not checked. Owner decision: no (0.4.1, 0.1.0, 0.2.0).
- **Real AWS DynamoDB and multi-node Cassandra** — the engines are tested against DynamoDB Local and single-node containers, with TLS tests on containers (REQ-112); the AWS service and a Cassandra cluster are not tested. Owner decision: no (0.3.0, 0.4.0).
- **DynamoDB limits** — a transaction holds at most 100 actions, and `meta/names` keeps all names in one item of 400 KB (about 3 000 long names); both are unverified against AWS, and a larger catalogue would need another layout. Owner decision: no (0.4.0, architecture risk).
