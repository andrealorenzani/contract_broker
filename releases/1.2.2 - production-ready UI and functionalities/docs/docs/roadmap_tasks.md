# Roadmap tasks: suggested versions

This is a suggestion for implementation order, not a commitment. It splits the items of the [roadmap](roadmap.md) into versions and batches. Each batch groups items that go together, for the reason given. The dependencies between batches are at the end. The version numbers follow the project rule from the next major version (2.0.0, opened after the 1.2.2 release): a patch for a fix or hardening, a minor for a new feature. Items the owner must decide first are marked; a batch that needs a decision waits for it.

## 2.0.x (patch): tooling and performance, no behaviour change

Goal: the release tooling and the test suite are faster and more reliable; users see no change.

- Doc-replace list lines — `scripts/doc-replace.sh adr` fails on "- ADR-NNN" list lines; fix the tool first, so the documents are edited with it.
- Export check of the development files — review the build workflow template and list the page data script among the copied files.
- Faster Rust test compilation — split the `broker` test binary to shorten the final gate.
- Key-value engines delete and page by bounded work — an ordered index and batched deletion; the results stay the same.
- Narrow screens scroll wide tables sideways — wrap the wide tables of the pages on a narrow screen.
- Browser specs run — `tests/browser/splash.spec.js` and `tests/browser/pages.spec.js` on a machine with a headless browser.

Depends on: none. Batch 2.0.x comes first, so the later batches are built with the fixed tools.

## 2.1.0 (minor): the API reference and the service pages

Goal: teams find an operation, a schema and a service faster in the browser; no owner decision needed.

- Copy link per API operation — one link per operation in the API reference (REQ-167).
- API reference order and search — the author's order and a search of schema names (REQ-167).
- Paging of the remaining lists — the endpoint and client documents and the API page endpoint listing are paged, as the other lists are (REQ-191 pattern).
- Browser Swagger 2.0 conversion coverage — the browser converts the Swagger 2.0 forms that the build converts, and refuses the rest by name.

Depends on: 2.0.x (the browser specs run, so the page changes are checked).

## 2.2.0 (minor): security decisions and the checks they enable

Goal: the security gaps that need an owner answer are closed once the answer is given. Waits for the owner decisions listed.

- Advisory gate by advisory class — owner decision first: which classes block; REQ-088 is the requirement that changes.
- Host check on the HTTPS listener — owner decision first: whether the rule covers every route (REQ-093).
- Import replacement by team — owner decision first: membership of accounts to teams (REQ-193).
- Command-line certificate reload and automatic watch of the certificate files — owner decision first: the control channel (REQ-091).
- Per-client rate limit — owner decision first: the values.
- Database password protection — owner decision first: which operating system store.

Depends on: the owner's answers. The advisory gate depends on 2.0.x (the CI checks run in the same way).

## 2.3.0 (minor): accounts and sign-in

Goal: the access model follows the owner's decisions. Waits for the owner decisions listed; they change the access model.

- Sign-in for REST reads — owner decision first (reads stay open until the owner changes it).
- Two-factor sign-in, password policy beyond length, e-mail confirmation of registration — owner decision first, one design for the sign-in.
- Custom roles, account deletion — owner decision first; they change the user list and the role model.
- Single sign-on — owner decision first; an external identity provider.

Depends on: 2.2.0 (the sign-in limit and the host check settle the sign-in design first).

## 2.4.0 (minor): services, faults and data

Goal: writers and administrators manage services, faults and stored data with less work. Waits for the owner decisions listed.

- Delete a single service and self-move by writers — owner decision first (who may move or delete).
- Map folding for crowded maps and the map size limit — owner decision first (the size).
- Fault start and end times, and the outage on an already faulty service (keep or reset) — owner decision first.
- Favicon — owner decision on the icon design.
- Commas in caCertificate paths — an XML list if asked; owner decision first.
- Alias limit — owner decision first (stricter rule).
- Key-value backfill alignment, contention on the shared records, DynamoDB billing mode — owner decisions first; each changes a stored layout.

Depends on: 2.2.0 for the security part of the owner decisions; the layout items need the measurement of a real catalogue.

## 2.5.0 (minor): analysis on real projects

Goal: fewer false reports and fewer unresolved calls in real projects. Needs real projects to measure on; no owner decision for the first three items.

- Camel default HTTP method — confirm on real camel-http calls; correct the analysis if it differs.
- Possible false break when only an error type is parsed — measure on a real project, then fix the comparison.
- Shallow constant propagation deeper than 3 and calls computed at runtime — measure the unresolved calls on a real project first.
- Kotlin versions beyond 2.x — check against the fixtures of each version.
- Spring Boot 4 with Camel 4.19 and later — run on a real project with JDK 21.
- Owner decisions, later in this batch: response types in the other call forms, path parameters by name (changes the user documentation), other Camel components, JDK and Jersey clients, HttpClient async and HttpClient 4, typed OkHttp and WebClient bodies, list and map configuration properties, enum, nullability and cookie comparison, meta-annotations and interface dispatch, verify reading only declared files, Spring Boot 2.x, other protocols, runtime verification.

Depends on: real projects and measurements (the owner supplies them).

## 2.6.0 (patch): checks on machines and accounts that the project does not have

Goal: the downloads and the README steps are proven on the machines users have. Each item needs an account, a machine or the owner; the work is done by the owner or on the named machine.

- Clean-machine run of the README steps, and the automated README check in CI.
- Full Docker image build, the first registry push to the GitHub Container Registry, and the image build finding `releases/*/RELEASE_NOTES.md`.
- Windows job for key-permission tests, and Docker Desktop key rule review.
- Set-up page in browsers, Snap and Flatpak browsers, Safari Secure cookie over `127.0.0.1`, browser acceptance of the self-signed CA certificate, and a check by hand on a Mac.
- Gradle 9 run, and the Gradle 8 leg without a second JDK (owner decision on the Gradle floor).
- Docker for the Rust coverage gate, and the measurements of handshake, throughput, analysis time, jar size, import, paging and retention.
- Confirm the first CI run after 0.1.1 is still green.

Depends on: an account or a machine for each item; no code dependency.

## 2.7.0 (minor): packaging and publication

Goal: the packages are signed and published where users expect them. Waits for accounts and owner decisions.

- Maven Central set-up (namespace record and repository secrets) — the owner's account first; then the publishing job runs.
- Signed and notarised macOS app, Windows SmartScreen signing, double-click start per platform, macOS and Windows builds with the new database drivers.
- Multi-architecture container images and other container registries — owner decision first (which architectures and which registry).
- Gradle Plugin Portal and the Gradle example project — owner decision first.
- Owner settings on GitHub are done by the owner (not a batch item).

Depends on: 2.6.0 (the first registry push and the clean-machine run show the packages work).

## 2.8.0 (patch): release automation

Goal: releases do not need hand steps that can be forgotten.

- Page data after a library update and the project page generation from the page data script — the release steps run `scripts/page-data.py`; owner decision first (when it runs).
- Old snapshots removed by hand — the page timeline tests read the release tags instead of the folders.
- Compact the architecture design notes and the superseded 0.4.0 page sections at each release.
- Picture sources in the repository and the splash picture size (owner decision: commit the owner's assets; the recompression is lossless only).
- Size and build time at release — measured at each release.

Depends on: 2.0.x (the export check) and the owner decisions.

## Later (owner decisions first, no batch yet)

- Stored records: time limit, archive and retention rules beyond the current switch; move data between database engines.
- Cassandra private certificate authority, OCSP stapling, automatic certificate issuance, mutual TLS for pipelines — each needs an external CA, service or the owner's choice of design.
- Redis cluster; competing writes on Cassandra; one TLS crypto provider (waits for the Cassandra driver).
- Fault notifications by e-mail or push, beyond direct callers, and effects of faults on verification — owner decisions on the fault model.
- Outage reports by monitoring tools, automatic fault detection, other protocols, runtime verification, Spring Boot 2.x.
- Translations of the project page, modal dialogs, bundled Swagger viewer, sending requests from the API reference.

## Dependencies between batches

- 2.0.x comes first: the tooling and the browser specs check every later change.
- 2.2.0 and 2.3.0 wait for the owner's decisions; 2.3.0 follows 2.2.0 because the sign-in design needs the lock and host decisions first.
- 2.4.0 waits for the owner decisions and for the measurements of 2.5.0 where a layout changes.
- 2.6.0 needs accounts and machines; 2.7.0 needs 2.6.0 (the first registry push and the clean-machine run).
- 2.1.0 and 2.5.0 are independent of the owner's decisions and of each other; 2.5.0 needs real projects.
- 2.8.0 follows 2.0.x; its owner decisions can be taken at any time.
