# Documentation notes (AI)

## Index of managed docs

- README.md — badges, what the project is, installation, usage (8 steps), latest changes (last 3 versions), documentation links, licence and poem
- docs/usage.md and docs/usage-*.md — usage index and detail documents (database, broker, configuration, plugin, decoration, pages, limitations, upgrade)
- docs/changelog.md — entries per version, newest first
- docs/roadmap.md — future work by area (Product Manager rewrites it at release, writes docs/roadmap_tasks.md)
- docs/workflow.md — workflow description (Documenter)
- docs/business*.md — owned by the product-manager; index ai-docs/business.md
- docs/architecture*.md — owned by the architect; index ai-docs/architecture.md
- docs/code*.md — owned by the principal-engineer; index ai-docs/code.md
- Community documents (CONTRIBUTING.md, CODE_OF_CONDUCT.md, SECURITY.md, SUPPORT.md) — root, not managed here

## Poem and README

- Last README poem: 2026-12-07 (POEM mode, opened 1.0.0 after 0.6.1; replaces the 0.0.1 poem). Rewritten only by /release POEM.
- README has no Known limitations section: the list is in docs/usage-limitations.md (linked from docs/usage.md).
- README "Installation" says no GitHub Release is published yet: true at 0.6.1 (no tag, no releases/ folder yet).

## Release hand-off: known limitations (RELEASE-CLEAN 0.6.1, for the Product Manager)

Source: docs/usage-limitations.md, completed with the open limits of docs/roadmap.md that are user-facing. The version is where the limit was introduced.

Database and outages:
- Redis cluster is not supported: one Redis server only (0.3.0).
- The operator runs and backs up each database server; the broker does not encrypt stored data: the SQLite file, the Redis and Cassandra servers and the DynamoDB tables are not encrypted by the broker (0.3.0).
- The memory store keeps nothing across a restart (0.3.0).
- The unencrypted opt-out sends the data unencrypted across the network; the broker writes a warning at start-up while it is set (0.3.0).
- The DynamoDB engine has not been tested against AWS; TLS to MySQL, Redis and Cassandra is tested only against TLS-enabled containers (REQ-112); DynamoDB uses on-demand billing, so the cost of each request falls on the owner account (0.3.0).
- Cassandra uses the operating system root certificates only, so a private certificate authority cannot secure its connections (0.3.0).
- The Cassandra `core` partition (verification results and outage history) is never purged and grows with use (0.3.0).
- An outage marks only the direct neighbours of the service on the map and does not fail builds (0.3.0).
- The outage and broken-contract histories have no time limit and cannot be edited or deleted (0.3.0, 0.4.0).
- Faults keep only the current state: there is no history of when a fault started or ended (0.2.0).
- Faults do not fail builds and do not change verification results (0.2.0).
- The map is not aimed at thousands of services; its response time is measured on 500 services and 5,000 calls only (0.2.0).
- An alias is limited to 100 characters, and an alias equal to the service own name is accepted (0.2.0).

Transport and accounts:
- The certificate reload is on the configuration page only: no command-line reload, no automatic watch of the files, no automatic issuance (0.4.1).
- When the certificate authority has expired, `certificate --force` makes a new one and every client must take the new `ca.crt` (0.6.1).
- TLS 1.3 only; no client certificates; no OCSP stapling (0.1.0).
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response (0.1.0).
- Plain HTTP exists only on `127.0.0.1` and carries passwords, session cookies and tokens without encryption on that machine, so other programs of the machine can read them; Safari may refuse the session cookie on loopback plain HTTP (0.6.1).
- Passwords, session cookies and tokens are accepted only over HTTPS or on plain HTTP from this machine; a plain connection from another machine is closed (0.6.1).
- Docker Desktop bind mounts: the key file check (REQ-149, 1.0.1) is not yet checked on Docker Desktop.
- Windows key permissions (REQ-150, 1.0.1): a new key file gets a protected access list for the current user; the Windows tests run only in CI (job `windows-keys`) and have not been executed yet.
- The initial password `password` is public until it is changed; whoever reaches the broker first can take the `admin` account (0.1.0).
- Registration answers 409 for a taken name, so it reveals which names exist (0.1.0).
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows (0.1.0).
- The four roles are fixed; there is no custom role (0.1.0).
- Only a length rule for passwords; no breach check and no second factor (0.1.0).
- Sign-in locks an account for 15 minutes after 5 failed attempts within 10 minutes; anyone can trigger it for any account, administrators included (0.4.1).
- Registration limits each client address to 10 per hour, so clients behind one proxy or NAT share one limit (0.4.1).
- Accounts cannot be deleted, only disabled; the user and team lists are not paginated (0.1.0).
- Changes on the configuration page take effect at once, without review, and each one is recorded in the history (who, when, setting, old and new value; never a password or token); most settings need a restart (0.1.0, 0.2.0).

Teams and ownership (0.4.0):
- A writer cannot move or delete a single service; an administrator moves a service with `admin service assign`; a single service cannot be deleted yet.
- Removing a team deletes its services and their data, but keeps the broken-contract archive and the outage history; neither can be edited or deleted.
- Team removals and service reassignments are recorded in the audit history (REQ-090).
- Each service has one owner, so a second team cannot publish under the same service name.
- A leaked team token can write for that team's services until an administrator revokes it (0.0.1).

Container (0.1.0):
- The container image is built for `linux/amd64` only.
- The first publication to the GitHub Container Registry is not verified until the first release tag.

Analysis (0.0.1 unless noted):
- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not skipped.
- Constant values are followed to a depth of 3; deeper URL constructions are reported as unresolved.
- Path template parameters are compared by position, not by name.
- Strict defaults can block a build on an external provider until the provider is declared or a Swagger file is attached.
- An external provider with no file declared in the POM is validated only if the broker holds a file for that service and exact version.
- `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files.
- Only Spring Boot 3.x and 4.x projects are analysed, with Jackson 2 or Jackson 3 annotations; Spring Boot 2.x is not supported; Spring Boot 4 is checked on a fixture project only; Kotlin is not tested.
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes.
- Request and response bodies of OkHttp and WebClient BodyInserters are untyped, so they are not compared.
- List and map configuration properties, and `@ConfigurationProperties` on `@Bean` methods, are not read.
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content.
- The last publish of a service and version replaces its definitions, so a version can change without a new version number.
- The broker has no pagination of the REST API and no retention of verification runs.

Camel, Apache HttpClient 5 and Retrofit (0.5.0):
- The Camel routes of the YAML DSL are not read, and only `camel-http` calls are read (other components are not checked).
- When a Camel route has no `httpMethod` and no method header, the analysis takes `POST` for a route with a body and `GET` otherwise; an assumption, not checked on real calls.
- The response of a Camel or Apache HttpClient 5 call carries no fields, so a change in a response field used by a consumer is not detected for these calls.
- The `java.net.http` (JDK) and Jersey clients are not analysed.
- Apache Camel 4.19 and later need Spring Boot 4 and JDK 21 for the starter; the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line.

Start, database and browsers:
- The launch address with its token is visible in the process list to other local users while the set-up runs (0.2.0).
- The Host check of the loopback plain listener and of the launcher refuses a reverse proxy that keeps the public Host header (`403 forbidden_host`) unless its host name is accepted (0.4.1).
- The database password is kept in clear in the settings file, protected only by file permissions (0.2.0).
- The set-up page does not show why a saved database failed to connect; the reason is only in the terminal log (0.2.0).
- The Windows executable is not signed, so SmartScreen warns on first start; macOS Gatekeeper may warn too (0.2.0).
- Browser checks run in headless Firefox only; Safari and Chromium are not checked (0.6.0).
- Not yet checked by hand: the double-click start on macOS and Windows, the certificate warning in Safari, Chrome and Firefox, and the set-up, configuration and map pages.

Distribution:
- The Maven Central publishing job and the example CI job have never run; publishing needs the owner Maven Central set-up first (0.2.0).
- A version published to Maven Central cannot be changed or deleted (0.2.0).
- The CI advisory check fails on every vulnerability advisory, not by severity (0.4.x, REQ-088).

## Consistency checks

- 0.6.1 RELEASE-CLEAN: docs-check ok.
- Fixed at 0.6.1 clean: architecture-security.md and architecture-accounts.md said "no login rate limit" and "no per-client rate limit" (true at 0.1.0 only; sign-in lock and registration limit exist from 0.4.1); CI runs `cargo deny` and `osv-scanner` (not "recommended later"); README "Spring Boot 3.x or later" aligned with the 3.x and 4.x analysis plus Apache Camel 4.
- Still differing (owner decides): docs/business-hardening.md REQ-088 says "planned" and "fails at high or critical severity"; CI runs `cargo deny --locked check advisories licenses` and the roadmap says every advisory fails. Product Manager to align the requirement with the CI.
- docs/business-access.md and README state the initial password `password` in clear (REQ-038, 0.1.0). Accepted by the user; kept.
- Cargo.toml `rust-version = "1.100"` still to confirm (principal-engineer); the README badge follows it.

## Open items

- RELEASE-CLEAN 0.6.1 compacted only the documents this pass touched (usage limitations source, architecture-security, architecture-accounts, README, this file). The other docs/*.md are not compacted yet: their owners re-clean them in their own pass.
- ai-docs/business.md index (Product Manager's file) differs from scripts/doc-index.sh: the 1.0.1 Camel section is one merged entry (L74-100) instead of six headings; 1.0.1 Camel "Known limitations (expected)" is missing; "(0.2.0)" is missing from the titles of the Business sections of business-start, business-map, business-distribution; business-distribution is not checked here. Product Manager to refresh with scripts/doc-index.sh.
- The project page (github_page/index.html, owned by the principal-engineer) must be regenerated from `github_page/after release.md` (Security and Libraries sections, see that file).

## Development log (short)

- 0.1.0 to 0.6.0: see docs/changelog.md (the notes keep only open items).
- 0.6.1 RELEASE-CLEAN (2026-12-06): known-limitations hand-off written above; README Spring Boot wording fixed; architecture-security and architecture-accounts rate-limit and CI facts fixed; github_page/after release.md created with the Documenter section.
- 0.6.1 release summary (RELEASE step 3.2, 2026-12-07): changelog release summary added under 0.6.1 (breaking notes included); README coverage badges 96.4 / 93.0; usage-limitations.md fixed (audit history REQ-090, TLS containers REQ-112; the set-up page reason item was not in that file, it is only in usage-upgrade.md as a 0.4.1 feature); notes limitations list updated. Open: Installation still says no GitHub Release is published yet, true only until the tag is pushed.
- 1.0.0 POEM (2026-12-07): README poem replaced (10 verses) after opening 1.0.0; no other README change. docs-check ok, version consistent.
- 1.0.1 business (2026-12-07): version set to 1.0.1; changelog entry 1.0.1 replaces the 1.0.0 entry; roadmap: REQ-091 item says configuration page only (REQ-050 exception), Camel 3 item rewritten for REQ-162. Business index in ai-docs/business.md checked against scripts/doc-index.sh: 9 entries missing or differing (see open items). docs-check ok, version consistent.
- 1.0.1 architecture (2026-12-07 18:44 +0000): plan ai-docs/architecture-plan-1.0.1.md, ADR-182 to ADR-201; docs/architecture-versions.md, architecture-build-tools.md and other architecture pages updated; changelog 1.0.1 architecture bullet; roadmap: 1.0.1 marks, sign-in proxy risk, Gradle Plugin Portal, Docker Desktop rule, caCertificate commas, Kotlin versions, set-up page in browsers, Windows ACL job, Gradle 9 run; roadmap_tasks marked [1.0.1]; ai-docs/ links removed from architecture pages. docs-check ok.

## Developments

- 1.0.1 code part (2026-12-07): badges 96.1% / 88.0%; README latest changes (1.0.1, 0.6.1, 0.6.0), Gradle snippet and plain HTTP wording; roadmap delivered items removed and four new items; usage-broker, usage-upgrade, usage-decoration, usage-limitations and architecture-certificate updated; scripts/version.sh checks the README Gradle snippet.
- 1.0.1 close (2026-12-07 22:31 +0000): usage-plugin.md has a Gradle section (task and extension names from the sources; the code-plugin page fixed to them); usage-limitations.md states REQ-150 (Windows) and REQ-149 (Docker Desktop) and that the Windows tests run only in CI; architecture-security, architecture-certificate, roadmap (Docker item removed as delivered by REQ-149) and notes limitations aligned. Open: docs/roadmap_tasks.md still says 'check the default access list on Windows' (Product Manager); docs/architecture-start.md says the settings file takes the profile folder's permissions on Windows (not checked). docs-check ok, version consistent.
- 1.0.2 fix (2026-12-07 23:31 +0000): changelog entry 1.0.2 (serde_json 1.0.157 security, nested upload refused, README plain HTTP sentence corrected); README latest changes now 1.0.2, 1.0.1, 0.6.1 (0.6.0 dropped); README line 49 replaced with the test text; poem kept. docs-check ok, version consistent.
- 1.1.0 business part (documenter): version set to 1.1.0; changelog entry added; roadmap marked [1.1.0] for the planned items and waiting reasons added to the others.

## Developments

- 1.1.0 architecture part (2026-12-08): changelog bullet; roadmap items added (Swagger viewer library, modal dialogs, REQ-179 single TLS provider, compaction of superseded 0.4.0 page sections at release); forbidden plan reference removed from docs/architecture-hardening.md.
- 1.1.0 code part (2026-12-08): roadmap delivered items removed (REQ-088, REQ-173, REQ-175, REQ-174, REQ-181, REQ-177, REQ-178, REQ-180, REQ-108, batch 6); REQ-179 kept as postponed; new items added (HTTPS listener Host rule, page tests before the next release, export check, page generation, API reference order/search/copy link/requests, outage reset, narrow screens, response types and false break); usage-ui, usage-configuration, usage-upgrade, usage-database, usage-decoration, usage-limitations, architecture-camel, architecture-libraries, README latest changes (1.1.0, 1.0.2, 1.0.1) and changelog bullets updated. Coverage badges untouched. docs-check ok. Open: docs/usage-plugin.md and docs/usage-broker.md not re-checked for the interface (no stale text found by grep).
- 1.1.0 close (2026-12-08): final consistency pass; README step 6 names (BookingEngine) and example address (https://127.0.0.1:8080) checked against example sources; docs/usage-broker.md gained the MCP accepted-host rule (+0 lines, index valid); docs-check ok; version 1.1.0 consistent.
- 1.2.0 business part (2026-12-08 19:21 +0000): version set to 1.2.0; changelog entry 1.2.0 (REQ-182 to REQ-193 planned); roadmap marks REQ-188, REQ-189, REQ-190, REQ-193 as planned for 1.2.0 and adds the accepted item on misspelled provider names. docs-check ok, version consistent. Open: none.
- 1.2.0 architecture part (2026-12-08): changelog bullet; roadmap: retention (runs, audit history, archive, core partition) and broker Swagger 2.0 dropped as decided, REQ-191/192 paging item replaced by remaining-lists and key-value paging items, Swagger browser limits, measurements added; docs-check run.
- 1.2.0 code part (2026-12-08): changelog 1.2.0 bullets rewritten as built (no "planned" wording); roadmap: delivered REQ-188/189/190/193 items removed, paging and key-value items, import replacement, Swagger 2.0 coverage and doc-replace list-line items added (duplicate Swagger limits item merged); docs/usage-plugin.md marks undeclaredProvider retired; README 1.2.0 latest change added, 1.0.1 dropped from the last three user-facing versions; docs-check ok, version consistent. Open: none.
- 1.2.0 close (2026-12-08): stale "planned" markers of delivered 1.0.1, 1.1.0 and 1.2.0 removed from docs/architecture*.md and docs/business*.md; README 1.2.0 latest change names retention; usage docs gained externalSwaggerDirectory (plugin, Gradle table, decoration), the retention area (usage-configuration, usage-ui, seven areas), Add external API (usage-ui), the 1.2.0 upgrade notes and latest change (usage-upgrade); usage-limitations: stale "no pagination, no retention" line replaced; docs-check ok, version 1.2.0 consistent. Open: docs/business-hardening.md REQ-179 "(planned, postponed from 1.1.0)" and docs/architecture-page.md "planned: plain loopback HTTP" left for their owners.
- 1.2.1 business part (2026-12-08 21:59 +0000): version set to 1.2.1; changelog entry 1.2.1 (REQ-194 and REQ-195 planned, REQ-179 stays postponed); roadmap Quality section gains the REQ-194 and REQ-195 items (owner request, no doc source); docs/business*.md stale wording fixed by the PM. docs-check ok, version 1.2.1 consistent. Open: none.
- 1.2.1 architecture part (2026-12-08 22:11 +0000): version already 1.2.1; changelog 1.2.1 gains the architecture bullet (ADR-238 to ADR-241); roadmap gains the Gradle 8 leg item (owner decision) and the cargo-nextest item; REQ-194 and REQ-195 items stay until the delivery; docs/architecture*.md read for stale claims. docs-check ok. Open: docs/architecture-quality.md (Continuous integration section, line about build.yml) describes the Temurin 21 install and CONTRACTBROKER_TEST_JDK21_HOME as existing before the code and CI change; the owner of the doc (architect) or the principal-engineer must confirm the wording at the close.
- 1.2.1 code part (2026-12-08 23:22 +0000): changelog 1.2.1 REQ-194/195 bullet rewritten as built, with the timed gate (763 s to 353 s); roadmap: delivered REQ-194 and REQ-195 items removed, Gradle 8 leg item notes that CI does not run the JDK 21 path, nextest item carries the 20 s measurement, new Rust test compile-time item; docs-check ok, version 1.2.1 consistent.
- 1.2.1 close (2026-12-08 23:23 +0000): JDK threshold checked (24 or later everywhere: changelog, architecture-quality, code, roadmap, scripts/java-coverage.sh; CI build.yml uses only java-version 17, no JDK 21 install); changelog 1.2.1 architecture bullet gains the 24-or-later condition; README 1.2.0 latest-changes bullet de-duplicated; README Latest changes stays 1.2.0, 1.1.0, 1.0.2 (1.2.1 and 1.0.3 are workflow or quality only); docs-check ok, version consistent.
- 1.2.2 code part (2026-12-09 00:17 +0000): version set to 1.2.2; changelog entry 1.2.2 (serde 1.0.230 moved from yanked 1.0.229; project page tests pass during a release); roadmap Quality section gains the page-data after library update and the snapshot deletion items; README unchanged (no user-facing change). docs-check run.
