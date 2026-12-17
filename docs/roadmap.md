# Roadmap

Ideas for future versions, in priority order: the most valuable and most urgent first. Each band says why it comes there. Each item says why it waits and names the version it comes from. The versions and batches that group these items, with their dependencies, are in [roadmap tasks](roadmap_tasks.md). Items the project accepts as they are are in [accepted limitations](#accepted-limitations); items the owner does not want are in [not planned](#not-planned).

## 1. Security (first)

Reason: a leaked token, an unprotected sign-in or a weak certificate lets the wrong people change the contracts; these are the most urgent for operators.

- **Advisory gate by advisory class** — the check of REQ-088 fails on every known security advisory, whatever its severity, because RustSec entries do not always carry a severity; a rule by class would let known low-impact entries pass. Owner decision: yes (which classes block). *Waits: owner decision.* (source: 0.4.1, known limitation; 1.1.0, REQ-088).
- **Sign-in for REST reads** — reads of the REST API need no account, so an untrusted account can read everything the REST API shows; requiring an account would close the gap. Owner decision: yes (reads stay open by the 0.4.0 decision until the owner changes it). *Waits: owner decision.* (source: 0.1.0, business decision).
- **Import replacement by any writer** — any writer or administrator can replace any service's definition through the import (REQ-193); restricting it to the owning team needs account-to-team membership. Owner decision: yes. *Waits: owner decision.* (source: 1.2.0, known limitation).
- **Host check on the HTTPS listener** — the HTTPS listener accepts any Host name on the routes other than `/mcp`, although REQ-093 reads as if every route checked it; the owner decides whether the rule covers every route. Owner decision: yes. *Waits: owner decision.* (source: 1.1.0, found while delivering REQ-175).
- **Single TLS crypto provider (REQ-179, postponed)** — the broker should keep one TLS crypto provider in its dependency tree; the Cassandra driver brings a second one, so the requirement waits for a change in that driver. *Waits: a change in the Cassandra driver.* (source: 1.1.0, postponed REQ-179).
- **Command-line certificate reload** — REQ-091 (configuration page only in 1.0.1): the certificate is reloaded from its files without a restart on the configuration page; the command line is an exception to the parity of REQ-050 and needs a control channel to the running listener. The files are not watched automatically either. Owner decision: yes (add the channel, or keep the page only). *Waits: owner decision.* (source: 0.4.1, postponed from the REQ-091 request).
- **Mutual TLS for pipelines** — the broker and the pipelines would authenticate each other with client certificates, in addition to the team write token. *Waits: owner decision.* (source: 0.6.1, business future work; 0.1.0, known limitation: no client certificates).
- **OCSP stapling** — the broker does not send certificate status responses to clients; stapling would speed the revocation check. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.0, known limitation).
- **Automatic certificate issuance** — the broker uses the certificate and key the operator provides; issuing them itself would remove the manual renewal. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.0, architecture decision).
- **Cassandra private certificate authority** — Cassandra trusts only the operating system's root certificates, so a private certificate authority cannot secure its connections. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.3.0, known limitation; 0.4.1).
- **Database password protection** — the database password is kept in the local settings file, protected only by file permissions; the operating system's secret store would be safer. Owner decision: yes (which store). *Waits: owner decision.* (source: 0.2.0, business future work).
- **Two-factor sign-in** — the sign-in uses a password only; a second factor would protect the configuration page. Owner decision: yes. *Waits: owner decision.* (source: 0.1.0, business future work).
- **Existing certificate without its chain** — a `tls/broker.crt` made before 2.1.0 holds the server certificate only, so browsers and assistants still see the chain as incomplete until the certificate is renewed (`--force`) or uploaded with its chain (REQ-212, REQ-214). *Waits: the owner renews or uploads the certificate.* (source: 2.1.0, known limitation).
- **Password policy beyond length** — only a length rule (at least 12 characters); complexity or breach checks would strengthen passwords. Owner decision: yes. *Waits: owner decision.* (source: 0.1.0, business future work).
- **E-mail confirmation of registration** — accounts are created without proof of an e-mail address; a confirmation step would limit fake accounts. Owner decision: yes. *Waits: owner decision.* (source: 0.1.0, business future work).
- **Per-client rate limit** — the broker does not limit the request rate of each client yet. *Waits: owner decision.* (source: 0.0.1, architecture).
- **Sign-in lock behind a shared proxy** — an address that is not in the trusted proxy list is seen as one address, so 5 failed sign-ins from any client behind it block sign-ins from all of them for 15 minutes; the page states this. Accepted for 1.0.1. *Waits: owner decision.* (source: 1.0.1, accepted risk of REQ-155).
- **Owner settings on GitHub** — the project page is published only after the owner sets the GitHub Pages source to GitHub Actions, and private vulnerability reporting must be enabled; both are owner tasks outside the repository. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.6.0, owner task).

## 2. Data and robustness

Reason: the stored history and the database must stay correct and bounded as use grows, and the broker must not refuse valid setups.

- **Fault start and end times** — faults keep only the current state, with no history of when a fault started or ended. Owner decision: yes (whether to keep the times). *Waits: owner decision.* (source: 0.2.0, known limitation).
- **Contention on the shared records** — with 50 simultaneous writers DynamoDB Local reached a p95 of about 4 s and 798 retries, caused by the shared meta record (REQ-115, measured); a layout with fewer shared records would cut the retries. Owner decision: yes (whether to change the layout). *Waits: owner decision.* (source: 0.4.1, measurement of REQ-115).
- **DynamoDB billing mode** — DynamoDB tables use on-demand billing, so the cost of each request falls on the owner's AWS account; a choice of billing mode would let the owner control it. Owner decision: yes. *Waits: owner decision.* (source: 0.3.0, architecture decision).
- **Key-value backfill alignment** — former grants go to the team with the first name in byte order on key-value engines, but to the team with the lowest id on SQL engines; one rule would make the upgrade the same on every engine. Owner decision: yes (which rule to keep). *Waits: owner decision.* (source: 0.4.0, deviation as built).
- **Key-value engines delete and page by reading** — the key-value engines delete expired runs in one unbatched call and page runs by reading them all; an ordered index and batched deletion would bound them. (source: 1.2.0, architecture decision).
- **Paging of the remaining lists** — only verification runs are paged in the database and the user and team lists of the configuration page are paged (REQ-192); other lists are read whole and sliced, and the endpoint and client documents and the API page endpoint listing are not paged. (source: 1.2.0, architecture decision).
- **Moving data between database engines** — changing the engine or the database does not move existing data; a migration would let an operator switch engines without losing the history. *Waits: owner decision.* (source: 0.3.0, out of scope).
- **Redis cluster** — 0.3.0 supports a single Redis server only; cluster support would need its own key layout and client set-up. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.3.0, known limitation).
- **Map size** — the interaction map is not aimed at thousands of services; filtering or paging the map would be needed for very large catalogues. *Waits: owner decision.* (source: 0.2.0, known limitation).
- **Competing writes on Cassandra** — several broker instances on one Cassandra cluster can still time out on competing lightweight transactions; each broker now serialises its own writes, not those of the other instances. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, known limitation).

- **Stored changed time of each API** — the API table computes the time of the last change when the page is read, by comparing the newest versions; a stored table (`api_state`, ADR-269) would make the page read one row per API. *Waits: a measured need on large catalogues.* (source: 2.1.0, ADR-269 not yet built).

## 3. Verification and analysis

Reason: the checks are the product's main value for teams; each gap is a missed break or a false report.

- **Camel default HTTP method** — a Camel call with no `httpMethod` and no method header is taken as `POST` when its route has a body and as `GET` otherwise; confirm this against real camel-http calls and correct the analysis if it differs. *Waits: a real project, measurement or release.* (source: 0.5.0, assumption).
- **Possible false break when only an error type is parsed** — when a call parses only an error response type, a change of that type may be reported as a breaking change of the success response. *Waits: a real project, measurement or release.* (source: 1.1.0, found while delivering REQ-181).
- **Response types not recorded in some call forms** — the response type and fields are recorded for HttpClient 5, `camel-http` and `camel-ahc` only where the code gives a response type; they are not recorded for Gson, readTree, XML and YAML routes, data format objects, Future replies and fields, so a breaking change of a response field is not detected there. *Waits: owner decision.* (source: 1.1.0, REQ-181; 0.5.0, ADR-143 and ADR-144).
- **Shallow constant propagation** — constant propagation stops at depth 3, so some real URL constructions are reported as unresolved; measure the unresolved calls on a real project before deepening it. *Waits: a real project, measurement or release.* (source: 0.0.1, architecture risk).
- **Calls computed only at runtime** — calls whose target is known only at runtime are reported as unresolved; a better way to resolve them would reduce the unresolved findings. *Waits: a real project, measurement or release.* (source: 0.0.1, known limitation).
- **Other Camel components** — only `camel-http` is analysed. *Waits: owner decision.* (source: 0.5.0, postponed from the 0.5.0 request).
- **Spring Boot 4 with Camel 4.19 and later** — the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line; Camel 4.19 and later need Spring Boot 4 and JDK 21 for the starter, and Spring Boot 4 is checked on a fixture project only. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.5.0, known limitation, ADR-148; 0.4.1 fixture).
- **Camel 3 with Spring Boot 2.x** — Camel 3 inside a Spring Boot 2.x project is postponed and stays refused with a clear message (REQ-130). *Waits: owner decision.* (source: 1.0.1, postponed from the REQ-162 request).
- **JDK HTTP client and Jersey client** — calls made with `java.net.http` and with the Jersey client are not analysed; the JDK client needs no extra library. *Waits: owner decision.* (source: 0.5.0, postponed from the 0.5.0 request).
- **HttpClient async API and HttpClient 4** — the asynchronous API of Apache HttpClient 5 and the HttpClient 4 library are not analysed. *Waits: owner decision.* (source: 0.5.0, ADR-144).
- **Kotlin metadata by version** — suspend return types and nullability are read from the Kotlin metadata and are tested with the Kotlin 2.x fixture only; other Kotlin versions need their own checks. *Waits: a real project, measurement or release.* (source: 1.0.1, risk of REQ-165; 0.0.1, known limitation: Kotlin projects were not tested).
- **Path parameters matched by position** — path template parameters are compared by position, not by name; the user documentation states it until names are compared. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Verify reads only declared files** — `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Meta-annotations and interface dispatch** — annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Typed bodies for OkHttp and WebClient** — request and response bodies of OkHttp and WebClient BodyInserters are untyped, so they are not compared. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Configuration properties of list and map type** — list and map properties, and `@ConfigurationProperties` on `@Bean` methods, are not read. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Breaking-change comparison scope** — enum values, nullability, cookies and non-JSON content are not compared yet. *Waits: owner decision.* (source: 0.0.1, known limitation).
- **Spring Boot 2.x support** — projects on Spring Boot 2.x are refused today. *Waits: owner decision.* (source: 0.0.1, out of scope).
- **Other protocols** — gRPC, GraphQL and messaging contracts are not checked. *Waits: owner decision.* (source: 0.0.1, out of scope).
- **Runtime or replay verification** — checks that run the application or replay traffic would catch what static analysis misses. *Waits: owner decision.* (source: 0.0.1, out of scope).
- **Outage reports by monitoring tools** — a provider's outage needs a token whose scope covers that provider; a shared reporting token for monitoring tools would need a new scope. *Waits: owner decision.* (source: 0.3.0, architecture security).
- **Automatic fault detection** — faults are set by a person or a tool; detecting failures automatically would remove that work. *Waits: owner decision.* (source: 0.2.0, out of scope).
- **Fault notifications by e-mail or push** — notifications show on the map and through the API and MCP only. *Waits: owner decision.* (source: 0.2.0, out of scope).
- **Fault notifications beyond direct callers** — notifications reach direct callers and direct dependencies only, not the whole chain. *Waits: owner decision.* (source: 0.2.0, out of scope).
- **Effects of faults on verification** — faults do not fail builds, change verification results or block deployments; a later version could decide otherwise. *Waits: owner decision.* (source: 0.2.0, out of scope).
- **Alias limit** — an alias is limited to 100 characters, and an alias equal to the service's own name is accepted; a stricter rule would be clearer. *Waits: owner decision.* (source: 0.2.0, known limitation).
- **Custom mandatory and expected annotations** — only the standard not-null annotations and the EXPECTED flag mark data as mandatory or expected; a team's own annotations would need a list or a setting. *Waits: owner decision.* (source: 2.1.0, postponed from REQ-210).

## 4. Features and usability

Reason: they make the broker easier to run and to read for large teams; none is urgent.

- **Narrow screens scroll wide tables sideways** — on a narrow screen the wide tables of the pages scroll sideways instead of wrapping. (source: 1.1.0, found in the interface work).
- **API reference order and search** — the API reference shows the operations and the properties in the order of the document, not in the author's order, and cannot search schema names. (source: 1.1.0, REQ-167).
- **Copy link per API operation** — the API reference has no link that points to one operation. (source: 1.1.0, REQ-167).
- **Browser Swagger 2.0 conversion coverage** — the browser converts only what the shared fixtures cover and refuses the rest by name; it does not reproduce the build's extra validation notes. (source: 1.2.0, known limitation).
- **Sending requests from the API reference** — the reference is view only (REQ-167); sending requests from it would need a bundled Swagger UI library. *Waits: owner decision.* (source: 1.1.0, REQ-167 and architecture decision).
- **Bundled Swagger viewer library** — the API page uses the broker's own OpenAPI rendering; a bundled Swagger viewer would be a later option if the own rendering does not cover what teams need. *Waits: owner decision.* (source: 1.1.0, architecture decision).
- **Delete a single service and self-move by writers** — a writer cannot yet delete one service or move one to another team; an administrator moves services with `admin service assign` or the configuration page, and a single service cannot be deleted. Owner decision: yes (who may move or delete a service, and whether a service may move to the team that owns it). *Waits: owner decision.* (source: 0.4.0, postponed from the 0.4.0 request).
- **Map folding for crowded maps** — a large map wrapped per team can become hard to read; folding groups or services would keep it usable. *Waits: owner decision.* (source: 0.4.0, postponed from the 0.4.0 request).
- **Outage on an already faulty service** — declaring an outage on a service that is already faulty resets its description and severity; the owner may want them kept. Owner decision: yes (keep or reset). *Waits: owner decision.* (source: 1.1.0, REQ-169).
- **Commas in caCertificate paths** — the trusted certificate list is comma-separated, so a path with a comma is not supported; an XML list is the future form if asked. *Waits: owner decision.* (source: 1.0.1, known limitation of REQ-154).
- **Favicon** — the web pages have no favicon, so browsers show a generic icon. Owner decision: yes (the icon design). *Waits: owner decision.* (source: 0.4.0, open item; 1.1.0).
- **Custom roles** — the four roles (`untrusted`, `reader`, `writer`, `admin`) are fixed; roles built from a list of rights would fit other organisations. *Waits: owner decision.* (source: 0.1.0, business decision).
- **Accounts cannot be deleted** — an account can only be disabled, so the user list only grows. *Waits: owner decision.* (source: 0.1.0, business future work).
- **Single sign-on** — accounts are local to the broker and their passwords are set by hand; an external identity provider would remove that work. *Waits: owner decision.* (source: 0.0.1, postponed in the business scope).
- **Translations of the project page** — the project page is in English only; a translation needs a copy of each page per language. *Waits: owner decision.* (source: 0.6.0, postponed from the 0.6.0 request).
- **Modal dialogs** — every top-menu entry has its own page; modal dialogs for short forms would be a later option, once the separate pages are in use. *Waits: owner decision.* (source: 1.1.0, architecture decision).
- **Editing in the web page** — the web page is read-only for contract definitions. *Waits: owner decision.* (source: 0.0.1, out of scope).
- **Search over the API table and the team tree** — the API table and the expandable team tree of 2.1.0 have no search box, which large catalogues will need. *Waits: owner decision.* (source: 2.1.0, out of scope of REQ-215 and REQ-216).
- **Changed time as a text difference** — the API table shows the publish time of the latest version whose API differs, not what changed in the API; a difference view would name the change. *Waits: owner decision.* (source: 2.1.0, known limitation of REQ-216).
- **Editing from the team tree** — definitions and faults cannot be changed from the tree, which stays read-only like the rest of the web page. *Waits: owner decision.* (source: 2.1.0, out of scope of REQ-215).

- **Confirm the removal of the `service` filter of the API table** — `/api?service=` no longer filters the API table since 2.1.0, and no link uses it any more (the endpoint list button opens `/teams?service=`); the owner confirms, then the filter parameter is removed from the page and its code. (source: 2.1.0, known gap).

## 5. Packaging and delivery

Reason: the downloads and the container image must work on the machines users have; each item below is a step before the first wide use.

- **Gradle Plugin Portal** — the Gradle plugin is published to Maven Central only (owner decision for 1.0.1); the Plugin Portal would let the plugins block resolve without a repository line. Later. *Waits: owner decision.* (source: 1.0.1, ADR-197).
- **Release note for the plugins off by default** — the 2.1.0 release note must say that the Maven, Gradle and Flutter Gradle plugins are off by default, how to turn them on (`-Dcontractbroker.skip=false`, `-Pcontractbroker.skip=false`, `contractBroker { skip = false }`, `contractBrokerFlutter { skip = false }`) and that a build which relied on the old default checks nothing. The decision is made; the note is part of the release. (source: 2.1.0, breaking default).
- **Gradle example project** — there is no Gradle example project, as the Maven examples have; the Gradle tasks are not hooked into `check` or `build`, so a Gradle build does not run the contract checks by itself. An end-to-end test with it comes after the example exists. *Waits: owner decision.* (source: 1.0.1, known limitation).
- **Gradle 9 run** — Gradle 9 is checked through the TestKit tests only, not through the Gradle API jar; run a real Gradle 9 build before it is recommended. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, risk of REQ-164).
- **Docker Desktop key rule review** — in the container the key-file check accepts a key whose owner differs from the broker process, the host keeps the owner-only rule; this is a judgment, so check it on Docker Desktop and review it with the first reports. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, ADR-185).
- **First registry push** — the publication to the GitHub Container Registry and the package visibility are unproven until the first `v*` tag; if the push is refused, REQ-042 reopens. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.0, code).
- **Full Docker image build** — the full image build was not run for 0.6.0; check it at the first release, and make sure the image build finds `releases/*/RELEASE_NOTES.md` in the tagged source. *Waits: a real project, measurement or release.* (source: 0.6.0, not run).
- **Multi-architecture container images** — the container image is built for `linux/amd64` only; images for several architectures would run on more hosts (REQ-041 and REQ-042 do not state the architectures). *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.0, business future work; known limitation).
- **Other container registries** — 0.1.0 publishes the image to the GitHub Container Registry only; Docker Hub or another registry would reach other users. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.0, business future work).
- **Signed and notarised macOS app** — the macOS executables are not signed or notarised; a signed app needs an Apple Developer membership and would open without the Gatekeeper steps. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.2.0, architecture decision).
- **Windows SmartScreen warning** — the Windows executable is not signed, so SmartScreen warns on first start. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.2.0, known limitation).
- **Double-click start per platform** — the double-click start depends on each operating system and needs its own packaging and checks. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.2.0, business future work).
- **macOS and Windows builds with the new dependencies** — the macOS and Windows executables have not been compiled with the new database drivers yet. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.3.0, open item).
- **Size and build time at release** — measure the container image size, the executable size and the build time at each release, since the new database drivers add weight. *Waits: a real project, measurement or release.* (source: 0.3.0, architecture risk).
- **Splash picture size** — the splash picture adds 1.2 MB to the binary and to the container image; a lossless recompression would reduce it. *Waits: owner decision.* (source: 0.6.0, postponed in the architecture decisions).
- **Picture sources in the repository** — `assets/images/` holds the splash and project page pictures and is not committed yet; committing it lets the build and the page use their sources. *Waits: owner decision.* (source: 0.6.0, repository state).
- **Project page generation from the page data script** — the page regeneration should run `scripts/page-data.py` and add one sentence per version, so that the generated tables and the timeline are not edited by hand. (source: 1.1.0, release work).
- **Page data after a library update** — a library update made during a release must be followed by `scripts/page-data.py` before the release snapshot, or the libraries table of the project page is stale; the release steps could run it automatically. *Waits: owner decision.* (source: 1.2.2, found while delivering the serde update).

- **Gradle example project** — the examples have a Maven set of projects but no Gradle project that runs the contract checks end to end with the Gradle plugin. (source: 2.1.0, future work).

## 6. Quality and tests

Reason: the checks that prove the product works on a clean machine and in real browsers, and the tests that must be deterministic.

- **Doc-replace list lines** — `scripts/doc-replace.sh adr` fails on "- ADR-NNN" list lines. (source: 1.2.0, tooling).
- **Chain check by hand at release** — at release, check by hand that Chrome, Firefox, Safari and an assistant accept the chain the HTTPS listener sends (REQ-212); the chain has not been tried in them yet. *Waits: the release check.* (source: 2.1.0, REQ-212 check).
- **Architecture pages of the old interface** — `docs/architecture-ui.md` and `docs/architecture-map.md` describe the 1.x web pages until the team tree and the API table are built; update them with that work. *Waits: the web page build.* (source: 2.1.0, documentation).
- **Export check of the development files** — the export check fails: the template of the build workflow must be reviewed, and the page data script must be listed among the files it copies. (source: 1.1.0, export check).
- **Old snapshots removed by hand** — deleting an old folder from `releases/` by hand breaks the page timeline tests of `tests/project_page.rs`; the tests could read the release tags instead of the folders. *Waits: owner decision.* (source: 1.2.2, found while delivering the release window fix).
- **Browser specs not run** — `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` were updated for the 1.1.0 pages and run only when a headless browser is on the machine; run them before the next release. (source: 0.6.0, not run; 1.1.0, updated).
- **Set-up page in browsers** — check by hand that the browsers accept the local redirect page that opens the set-up address (REQ-089, ADR-187); the page is a file address and has not been tried in a browser. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, ADR-187).
- **Snap and Flatpak browsers** — a browser installed as a Snap or Flatpak package may not open `setup-open.html` in the hidden settings folder; check the set-up page with those browsers. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, known limitation).
- **Windows job for key-permission tests** — the Windows key rules (REQ-150) are tested in a CI job on a Windows runner; the Windows key permission tests run only in CI and have never been executed; check that the job runs green. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 1.0.1, build plan).
- **Clean-machine run of the README steps** — the Docker MySQL 8 steps, the certificate command, the HTTPS start, the sign-in, the team token, the POM and `mvn install`, and `scripts/example-run.sh` have not been run on a clean machine with a real MySQL server; run them and record the result. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.5.0 and 0.6.1, assumption).
- **Automated check of the README steps** — the usage steps are not run by continuous integration; a copy-paste check would catch a stale step. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.5.0, postponed from the 0.5.0 request).
- **Check by hand on a Mac and in browsers** — Finder opens the macOS executable and the release notes give the Gatekeeper allow step; Safari, Chrome and Firefox accept the launcher certificate after the warning; the set-up, configuration and map pages work in a browser. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.2.0, architecture risk and manual checks).
- **Safari Secure cookie over plain 127.0.0.1** — verify that Safari accepts a Secure cookie over plain HTTP on `127.0.0.1`; if it refuses, the sign-in cookie rule of REQ-045 and REQ-123 needs a decision. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.6.1, assumption to verify).
- **Browser acceptance of the self-signed CA certificate** — verify that Chrome, Firefox and Safari accept the self-signed certificate flagged as a CA; the fallback is a separate CA and leaf certificate, which rewrites REQ-146. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.6.1, assumption to verify).
- **Confirm the first CI run after 0.1.1** — the Google mirror and the Maven cache changes are unproven until the first CI run is green; check the logs and the mirror use. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.1.1, CI fix).
- **Gradle 8 leg without a second JDK** — the Gradle plugin test runs the Gradle 8.11.1 build on JDK 21 (`CONTRACTBROKER_TEST_JDK21_HOME`), because Gradle 8.x does not run on JDK 25 or 26; CI does not exercise this JDK 21 path yet. Raising the Gradle floor to 9.4.1 would remove the need, but it drops the Gradle 8 range. *Waits: owner decision.* (source: 1.2.1, ADR-238).
- **Faster Rust test runner** — cargo-nextest could save about 20 s of the Rust suite; it is a new tool, so it is still to be adopted. *Waits: a decision on a new tool.* (source: 1.2.1, ADR-239 alternative, measured in the 1.2.1 gate).
- **Faster Rust test compilation** — the `broker` test binary dominates the compile time of the Rust suite; splitting it would shorten the gate further. (source: 1.2.1, timed final gate).
- **Handshake and throughput measurements** — the HTTPS handshake and throughput figures are assumptions until `tests/measure.rs` runs at release. *Waits: a real project, measurement or release.* (source: 0.6.1, assumption).
- **Analysis time and jar size at release** — measure the analysis time of a project and the size of the Maven plugin jar, with the Camel, Apache HttpClient 5 and Retrofit libraries, at each release. *Waits: a real project, measurement or release.* (source: 0.5.0, quality measure).
- **Measurements of import, paging and retention** — the import time, the paging cost and the retention pass time are assumptions until they are measured on a real catalogue. *Waits: a real project, measurement or release.* (source: 1.2.0, architecture assumptions).
- **Docker for the Rust coverage gate** — the Rust tests of the database engines run against containers, so the coverage gate needs Docker on the machine. *Waits: an external account, service, CA, or another operating system or hardware.* (source: 0.3.0, architecture quality).
- **Compact the architecture design notes at release** — the design notes, about 530 lines, are compacted at each release. *Waits: a real project, measurement or release.* (source: 0.6.0, architecture).
- **Compact the superseded 0.4.0 page sections at release** — the page sections superseded by the 1.1.0 interface are removed at the next release, when the snapshot is taken. (source: 1.1.0, documentation clean-up).

- **Playwright browser spec not run** — `tests/browser/pages.spec.js` was changed for the team tree and the API table but has not been run; run it and fix what it finds. (source: 2.1.0, future work).
- **Code documents for the new modules** — `docs/code-security.md` and `docs/code-architecture.md` need the new modules of 2.1.0 at the next release consolidation. (source: 2.1.0, documentation).

- **Run the local stack end to end in CI** — `deploy/local-stack/compose.yaml` (broker, latest MySQL over TLS with the certificate of the same authority) has not been started yet; a CI job would start it, check the broker's HTTPS health and the database connection, and stop it. (source: 2.1.0, the stack is written but not run).

## 7. Flutter apps

- **Flutter sample app and Android build in CI** — an example Flutter app in `example/` that calls the Spring Boot example service, so both checks have an end-to-end example, and an Android build in the CI workflow (source: 2.0.1, postponed from REQ-206).
- **Try the Flutter Gradle plugin on a real app** — the plugin has not yet been run in a real Flutter app build; run it, fix what it finds and document the result (source: 2.0.1, known limitation).
- **Switch for the Dart command line** — the `contract_broker_flutter` command has no `contractbroker.skip` switch, as it is a command and not a plugin; a CI that must skip it has to leave the command out. *Waits: owner decision.* (source: 2.1.0, architecture decision).
- **First publication of the Dart packages to pub.dev** — the first publication of `contract_broker_annotations` and `contract_broker_flutter` must be done by hand by the owner before the automated publishing works (source: 2.0.1, assumption, not verified).
- **Older Flutter and Dart versions** — the packages require Dart SDK `^3.14.3`, which is strict; support older versions and check possible analyzer version conflicts with other packages (source: 2.0.1, known limitation).
- **Dart reader limits** — the reader does not read `dio` `BaseOptions.baseUrl`, follows responses only inside the calling function, does not resolve `Uri(path:)` and `Uri.replace`, and the Dart annotation has no severity (source: 2.0.1, known limitation).
- **iOS build plugin** — an iOS build step (Xcode) for the checks; today iOS apps are checked only through the Flutter command line (source: 2.0.1, known limitation).
- **Flutter web and desktop** — checks for Flutter web and desktop apps (source: 2.0.1, not yet analysed).
- **Other HTTP packages** — read calls of HTTP packages other than `http` and `dio` (source: 2.0.1, not yet analysed).
- **EXPECTED flag in the Dart annotation library** — the Dart package `contract_broker_annotations` has no EXPECTED flag and no mandatory marker yet, so a Flutter consumer cannot flag the data it needs as the Java library allows (REQ-210). (source: 2.1.0, postponed from REQ-210).

## Accepted limitations

Reason: the owner accepted these, or they follow from the design; no roadmap item is planned. Each one is also stated in the human documents.

- **Stored data is not encrypted by the broker** — the SQLite file, the Redis and Cassandra servers and the DynamoDB tables are encrypted, if at all, by the operator, who runs and backs up each database server (0.3.0, design).
- **Memory store keeps nothing across a restart** — it serves trials and tests (0.3.0, design).
- **Unencrypted database opt-out** — an operator may send the database data unencrypted; the broker writes a warning at each start while it is set (REQ-086, 0.3.0).
- **Stored records have no time limit by default** — outage and broken-contract histories are kept with no time limit and cannot be edited or deleted by hand (REQ-069); an administrator may switch retention on, which is off by default and deletes verification runs and audit history past their limits (REQ-189, REQ-190, 1.2.0).
- **Faults reach direct neighbours and never fail builds** — an outage marks only the direct neighbours of the service on the map and does not change verification results (REQ-065 to REQ-068, 0.3.0).
- **TLS 1.3 only** — TLS 1.2 clients are refused (REQ-111, 0.1.0); HSTS keeps browsers on HTTPS for a year after the last HTTPS response (0.1.0); no client certificates and no OCSP stapling (see the security items).
- **Plain HTTP on `127.0.0.1`** — passwords, session cookies and tokens travel unencrypted on that machine, so other programs of that machine can read them; this is the one risk the owner accepted (0.6.1, REQ-138, REQ-123). Safari may refuse the session cookie on loopback plain HTTP (see the quality items).
- **Plain connections from another machine are refused**, and a reverse proxy works only when its host name is listed (REQ-093, REQ-147, 0.6.1).
- **Key file checks are partial** — the key-file check refuses a key that other accounts can read; on a Docker Desktop bind mount it is not yet checked (REQ-149, 1.0.1); a new Windows key file gets a protected access list for the current user, and a key other accounts can read is refused (REQ-150, 1.0.1).
- **Initial administrator public until changed** — the account `admin` with password `password` is open to whoever reaches the broker first, until its password is changed; accepted by the owner (0.1.0, REQ-038).
- **Registration reveals taken names** — registration answers 409 for a taken name, because a name must be unique (0.1.0, REQ-072).
- **Registration limit per address** — registration is limited to 10 per hour for each client address, so clients behind one proxy or NAT share one limit (0.4.1).
- **Sign-in limit per address** — 5 failed sign-ins within 10 minutes refuse sign-ins from that address for 15 minutes; administrator accounts are never locked, but the address limit applies to them too (REQ-155, 1.0.1).
- **Reads open without an account** — see the security item "Sign-in for REST reads" for the open decision (0.4.0, owner answer Q1).
- **Only a length rule for passwords; four fixed roles; accounts only disabled** — see the security and features items (0.1.0).
- **Configuration changes apply at once, without review** — each change is recorded in the history (REQ-090); most settings need a restart, which the page states (0.1.0, 0.2.0).
- **One owner per service** — a second team cannot publish under the same service name (REQ-072, design).
- **Leaked team token** — it writes for its team's services until an administrator revokes it (0.0.1, design).
- **Removing a team removes its services** — the broken-contract archive and the outage history stay, and neither can be edited or deleted; services return only when another team registers them again (REQ-081, owner decision 0.4.0).
- **Splash shown once per origin** — the splash is remembered per browser and per origin (scheme, host and port), so each listener shows it once (0.6.0, architecture decision).
- **Misspelled external provider names are not caught** — a provider with no declaration is external, so a misspelled name is treated as external and is not reported; the build output lists it (1.2.0, owner accepted, REQ-188).

## Not planned

Reason: the owner decided not to do these now (owner decision: no); each one can be reopened by the owner.

- **Browser checks in Safari and Chromium** — the page checks run in headless Firefox only; Safari may refuse the Secure session cookie on plain loopback HTTP, and Chromium is not checked. Owner decision: no (0.4.1, 0.1.0, 0.2.0).
- **Real AWS DynamoDB and multi-node Cassandra** — the engines are tested against DynamoDB Local and single-node containers, with TLS tests on containers (REQ-112); the AWS service and a Cassandra cluster are not tested. Owner decision: no (0.3.0, 0.4.0).
- **DynamoDB limits** — a transaction holds at most 100 actions, and `meta/names` keeps all names in one item of 400 KB (about 3 000 long names); both are unverified against AWS, and a larger catalogue would need another layout. Owner decision: no (0.4.0, architecture risk).
