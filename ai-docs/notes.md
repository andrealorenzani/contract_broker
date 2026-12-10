# Documentation notes (AI)

## Index of managed docs

- README.md — badges, what the project is, installation, usage (8 steps), latest changes (last 3 versions), documentation links, licence, poem
- docs/usage.md and docs/usage-*.md — usage index and detail documents (database, broker, configuration, plugin, decoration, ui, limitations, upgrade)
- docs/changelog.md — entries per version, newest first
- docs/roadmap.md — future work by area (Product Manager rewrites it at release, writes docs/roadmap_tasks.md)
- docs/problems.md — open problems found while delivering (Documenter)
- docs/workflow.md — workflow description (Documenter)
- docs/business*.md — owned by the product-manager; index ai-docs/business.md
- docs/architecture*.md — owned by the architect; index ai-docs/architecture.md
- docs/code*.md — owned by the principal-engineer; index ai-docs/code.md
- Community documents (CONTRIBUTING.md, CODE_OF_CONDUCT.md, SECURITY.md, SUPPORT.md) — root, not managed here

## Poem and README

- Last README poem: 2026-12-09 (POEM mode, opened 2.0.0 after 1.2.2). Rewritten only by /release POEM.
- README has no Known limitations section: the list is in docs/usage-limitations.md (linked from docs/usage.md). Its cleaned copy is the hand-off below.
- Latest changes in README: 2.0.1, 1.2.0, 1.1.0 (1.2.1, 1.2.2, 1.0.2 and 1.0.3 are not in the last three user-facing versions).

## Developments

- 2.0.1 (business, 2026-12-10): REQ-196 to REQ-206 planned (mobile, splash picture); Gradle plugin on Maven Central (1.2.2) fixed in README and docs-distribution; `version.sh published 1.2.2`.
- 2.0.1 (code, 2026-12-10): REQ-196 to REQ-205 implemented (Dart packages, Flutter Gradle plugin), REQ-206 planned. Fixed the BSD-3-Clause statement in docs/business.md (only the Dart annotation package is BSD-3-Clause). README: Flutter usage, Flutter Gradle plugin (not yet tried on a real app), licence line for the Dart package; Latest changes now 2.0.1, 1.2.0, 1.1.0. Roadmap section 7 (Flutter apps). Changelog 2.0.1 rewritten, workflow bullet added.

## Release hand-off: known limitations (RELEASE-CLEAN 1.2.2, for the Product Manager)

Source: docs/usage-limitations.md (cleaned). The version is where the limit was introduced, when recorded ("n/r" = not recorded in the sources).

Database and outages:
- Redis cluster is not supported: one Redis server only (0.3.0).
- The operator runs and backs up each database server; the broker does not encrypt stored data: the SQLite file, the Redis and Cassandra servers and the DynamoDB tables (0.3.0).
- The memory store keeps nothing across a restart (0.3.0).
- The unencrypted opt-out sends the data unencrypted across the network; the broker writes a warning at start-up while it is set (0.3.0).
- The DynamoDB engine has not been tested against AWS; TLS to MySQL, Redis and Cassandra is tested only against TLS-enabled containers (REQ-112); DynamoDB uses on-demand billing, so the cost of each request falls on the owner account (0.3.0).
- Cassandra uses the operating system root certificates only, so a private certificate authority cannot secure its connections (0.3.0).
- An outage marks only the direct neighbours of the service on the map and does not fail builds (0.3.0).
- The outage and broken-contract histories have no time limit and cannot be edited or deleted (0.3.0, 0.4.0).

Transport and accounts:
- The certificate reload is on the configuration page only: no command-line reload, no automatic watch of the files, no automatic issuance (0.4.1).
- TLS 1.3 only; no client certificates; no OCSP stapling; HSTS keeps browsers on HTTPS for a year after the last HTTPS response (0.1.0).
- Plain HTTP exists only on `127.0.0.1` and carries passwords, session cookies and tokens unencrypted on that machine, so other programs of the machine can read them; Safari may refuse the session cookie on loopback plain HTTP (0.6.1).
- Passwords, session cookies and tokens are accepted only over HTTPS or on plain HTTP from this machine; a plain connection from another machine is closed (0.6.1).
- The key file check refuses a key that other accounts can read; on a Docker Desktop bind mount it is not yet checked (REQ-149, 1.0.1).
- Windows: a new key file gets a protected access list for the current user, and a key that other accounts can read is refused; the Windows tests run only in CI and have not been run yet (REQ-150, 1.0.1).
- The initial password `password` is public until it is changed; whoever reaches the broker first can take the `admin` account (0.1.0).
- Registration answers 409 for a taken name, so it reveals which names exist (0.1.0).
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows (0.1.0).
- The four roles are fixed; there is no custom role (0.1.0).
- Only a length rule for passwords; no breach check and no second factor (0.1.0).
- Sign-in locks an account for 15 minutes after 5 failed attempts within 10 minutes; anyone can trigger it for any account, administrators included (0.4.1). Registration limits each client address to 10 per hour, so clients behind one proxy or NAT share one limit (0.4.1).
- Accounts cannot be deleted, only disabled; the user and team lists are not paginated (0.1.0).
- Changes on the configuration page take effect at once, without review, and each one is recorded in the history (who, when, setting, old and new value; never a password or token); most settings need a restart (0.1.0, 0.2.0).

Teams and ownership:
- A writer cannot move or delete a single service; an administrator moves a service with `admin service assign`, and a single service cannot be deleted yet (0.4.0).
- Removing a team deletes its services and their data, but keeps the broken-contract archive and the outage history; neither can be edited or deleted (0.4.0).
- Team removals and service reassignments are recorded in the audit history (REQ-090).
- Each service has one owner, so a second team cannot publish under the same service name (0.4.0).
- A leaked team token can write for that team's services until an administrator revokes it (0.0.1).

Container:
- The container image is built for `linux/amd64` only (0.1.0).
- The first publication to the GitHub Container Registry is not yet verified until the first release tag (0.1.0).

Analysis:
- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not skipped (0.0.1).
- Constant values are followed to a depth of 3; deeper URL constructions are reported as unresolved (0.0.1).
- Path template parameters are compared by position, not by name (0.0.1).
- Strict defaults can block a build on an external provider until the provider is declared or a Swagger file is attached (n/r).
- An external provider with no file declared in the POM is validated only if the broker holds a file for that service and exact version (n/r).
- `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files (0.0.1).
- Only Spring Boot 3.x and 4.x projects are analysed, with Jackson 2 or Jackson 3 annotations; Spring Boot 2.x is not supported; Spring Boot 4 is checked on a fixture project only (0.0.1, 0.4.1 fixture).
- Kotlin is read from compiled classes; Kotlin metadata by version is still a known limit (1.0.1, REQ-165).
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes (0.0.1).
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content (0.0.1).
- Request and response bodies of OkHttp and WebClient BodyInserters are untyped, so they are not compared (0.0.1).
- List and map configuration properties, and `@ConfigurationProperties` on `@Bean` methods, are not read (0.0.1).
- The last publish of a service and version replaces its definitions, so a version can change without a new version number (n/r).
- Retention is off by default: until an administrator turns it on, verification runs and audit history are kept without a time limit (1.2.0).

Camel, Apache HttpClient 5 and Retrofit:
- Camel routes in YAML are read; only `camel-http` and `camel-ahc` calls are read; other components are not checked (0.5.0).
- When a Camel route has no `httpMethod` and no method header, the analysis takes `POST` for a route with a body and `GET` otherwise; an assumption, not checked on real calls (0.5.0).
- The response type and fields of a Camel, Apache HttpClient 5 or camel-ahc call are recorded only where the code gives a response type (REQ-181): not for Gson, `readTree`, XML and YAML routes, data format objects, Future replies or fields, so a change in a response field used by a consumer is not detected there; a call that parses only an error response type may report a break that does not affect the success response (1.1.0).
- The `java.net.http` (JDK) and Jersey clients are not analysed (0.5.0).
- Apache Camel 4.19 and later need Spring Boot 4 and JDK 21 for the starter; the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line (0.5.0).

Start and database:
- The launch address with its token is visible in the process list to other local users while the set-up runs (0.2.0).
- The Host check of the loopback plain listener and of the launcher refuses a reverse proxy that keeps the public Host header (`403 forbidden_host`) unless its host name is accepted (0.4.1).
- The database password is kept in clear in the settings file, protected only by file permissions (0.2.0).
- Not yet checked by hand: the double-click start on macOS and Windows, the certificate warning in Safari, Chrome and Firefox, and the set-up, configuration and map pages (n/r).

Map, faults and aliases:
- Faults keep only the current state: there is no history of when a fault started or ended (0.2.0).
- Faults do not fail builds and do not change verification results (0.2.0).
- The map is not aimed at thousands of services; its response time is measured on 500 services and 5,000 calls only (0.2.0).
- An alias is limited to 100 characters, and an alias equal to the service own name is accepted (0.2.0).
- The Windows executable is not signed, so SmartScreen warns on first start; macOS Gatekeeper may warn too (0.2.0).

Distribution:
- The Maven Central publishing job and the example CI job have never run; publishing needs the owner Maven Central set-up first (0.2.0).
- A version published to Maven Central cannot be changed or deleted (0.2.0).
- The CI advisory check fails on every vulnerability advisory, not by severity (0.4.x, REQ-088).

## Consistency checks

- 1.2.2 RELEASE-CLEAN: docs-check ok. README: the stale sentence "Prebuilt executables ... will be attached" removed (the Installation paragraph above it already says they are published). usage-limitations: double blank line removed. Roadmap: Kotlin item wording fixed (duplicated "planned" and "not tested" phrases merged).
- Open, roadmap (Product Manager): the item "Project page tests at the next release" (Quality section) is delivered by 1.2.2 (changelog Fixed entry, docs/problems.md item closed) but still listed; remove it at the next roadmap pass.
- Open, business (Product Manager): docs/business-hardening.md REQ-088 says "fails at high or critical severity", CI runs `cargo deny` and `osv-scanner`, and the roadmap says every advisory fails; align the requirement with the CI.
- Open, business (Product Manager): docs/business-access.md and README state the initial password `password` in clear (REQ-038, 0.1.0). Accepted by the user; kept.
- Open, architecture (architect): docs/architecture-page.md still says "planned" for the 1.0.1 loopback change (delivered).
- Open, principal-engineer: Cargo.toml `rust-version = "1.100"` to confirm; the README badge follows it.
- Open, Product Manager: ai-docs/business.md index differs from scripts/doc-index.sh (1.0.1 Camel section merged into one entry, one "Known limitations (expected)" entry missing, "(0.2.0)" missing in three Business section titles). Refresh with scripts/doc-index.sh.
- Not re-read in full in this pass (only grep-checked for stale wording): docs/usage-*.md other than limitations, docs/architecture*.md, docs/code*.md, docs/business*.md, docs/workflow.md, docs/changelog.md (only the top entries). Their owners clean them in their own RELEASE-CLEAN pass.

## Open items

- Future work (documenter, from the 1.2.2 release, not in the roadmap): docs/code-architecture.md diagram omits some edges its tables list (health to api and store, mcp to store, web to api, some Java plugin POM edges) (principal-engineer); architecture docs and business sub-documents were only partly compacted at this release (architect, product-manager); .claude/skills/clone-workflow/check.sh fails (build.yml template review, scripts/page-data.py missing from the manifest) (workflow change owner, via /change-workflow).
- The project page (github_page/index.html, owned by the principal-engineer) is regenerated from `github_page/after release.md` at step 6 of /release.
- Owner tasks outside the repository, as the roadmap lists them: GitHub Pages source, private vulnerability reporting, Maven Central set-up.

## Development log (short)

- 0.1.0 to 1.2.1: see docs/changelog.md (the notes keep only open items).
- 1.2.0 to 1.2.1: business, architecture, code and close parts documented; changelog and roadmap updated (details in docs/changelog.md and docs/roadmap.md).
- 1.2.2 code part (2026-12-09 00:17 +0000): version set to 1.2.2; changelog entry 1.2.2 (serde 1.0.230 moved from yanked 1.0.229; project page tests pass during a release); roadmap Quality section gains the page-data after library update and the snapshot deletion items; README unchanged (no user-facing change).
- 1.2.2 RELEASE-CLEAN (2026-12-09): hand-off above; github_page/after release.md created with the Documenter section; docs/usage-limitations.md, docs/roadmap.md and README cleaned; docs-check ok; version unchanged at 1.2.2.
- 1.2.2 RELEASE (2026-12-09): changelog gets `### Release 1.2.2 — production-ready UI and functionalities` with the summary since 0.6.1 and bullets for the library updates, the store split (ADR-242) and the document consolidation; docs/business.md batch 6 of 1.1.0 is now stated as delivered (the "not confirmed" wording is gone; the 1.1.0 entry already said the tests were made deterministic); README Latest changes unchanged (1.2.2 has no user-facing change); version unchanged at 1.2.2; roadmap and poem not touched.
- 2.0.0 POEM (2026-12-09 23:58 +0000): README poem replaced (10 verses, 1-9 end with backslash) for the 1.2.2 release and the open 2.0.0 version; no other README change; docs-check ok; version unchanged at 2.0.0.
- 2.0.1 architecture part (2026-12-10 00:55 +0000): changelog 2.0.1 gets the architecture bullet (Flutter apps ADR-243 to ADR-260, README splash picture planned); docs/architecture.md index line of the splash screen mentions the planned README picture; version unchanged at 2.0.1; docs-check ok; no inconsistency left.
- 2.0.1 close part (2026-12-10): README Latest changes now lists 2.0.1, 2.0.0 and 1.2.2 (last three user-facing versions); docs-check ok; version consistent at 2.0.1; no doc says the Java artefacts or the Gradle plugin are missing from Maven Central, and only the Dart annotation package is BSD-3-Clause; roadmap Flutter section already holds this development's future work, not changed.
- Open for the owner: docs/usage-limitations.md says the Maven Central publishing job has never run, while README and changelog say the 1.2.2 artefacts are on Maven Central; the two facts conflict and need the owner's check (documenter, not changed).
- 2026-12-10 — 2.0.1: stale Maven Central wording removed (publishing job has run, 1.2.2 on Maven Central) in business-distribution, business-later, usage-limitations, roadmap, architecture-distribution and architecture-mobile; changelog bullet added; docs-check ok.
