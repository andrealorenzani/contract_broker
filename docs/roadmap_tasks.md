# Roadmap tasks: suggested versions

This is a suggestion for implementation order, not a commitment. Items marked [1.0.1] are in version 1.0.1, which follows its own order (certificates and sign-in, then analysis, then documents and packaging); the batches below are the earlier suggestion for the other items. It splits the items of the [roadmap](roadmap.md) into versions and batches. Each batch goes together for the reason given; the dependencies between batches are listed at the end. The version numbers follow the project rule: a patch for a small fix or hardening, a minor for a new feature. Items the owner must decide first are marked, and a batch waits for that decision.

## 0.6.2 (patch): supply chain and test stability

Goal: the dependency and workflow checks run and pass, and the test suite is deterministic.

- Dependency advisory and licence check in CI (REQ-088) — first, so every later change is checked.
- Yanked crate versions in Cargo.lock (`sha2`, `pin-project-lite`) — needed before REQ-088 can pass.
- Lint the workflow file (REQ-108) — small, catches broken CI before it runs.
- Flaky account test and flaky Cassandra conformance test — make the suite deterministic before adding tests.
- Confirm the first CI run after 0.1.1 — a check of logs already in place.

Depends on: none. Owner decision needed for the "advisory gate by advisory class" item; it can wait for 0.7.x.

## 0.6.3 (patch): secure set-up and certificate checks

Goal: the local set-up and the first run do not leak a token, and the certificate works in the browsers people use.

- Set-up token off the command line (REQ-089) [1.0.1] — needs the owner's answer on how the token is passed.
- Browser acceptance of the self-signed CA certificate (Chrome, Firefox, Safari) and Safari Secure cookie over plain `127.0.0.1` — checks by hand; fix the requirement if one fails.
- Key file check on Docker Desktop bind mounts [1.0.1] — avoids a false refusal in the container.
- Windows key permissions [1.0.1] — check the default access list on Windows.

Depends on: the browser checks of this batch decide whether REQ-045, REQ-123 and REQ-146 need a rewrite; if they do, that rewrite comes first.

## 0.7.0 (minor): administration, certificates and sign-in

Goal: an administrator can manage certificates and sign-in safely without the command line.

- Command-line certificate reload (REQ-091) [not in 1.0.1: the configuration page part is in 1.0.1] — needs a control channel to the running listener; owner decision first.
- Certificate form on the configuration page [1.0.1] — builds on the command of REQ-146.
- Friendlier renewal for an expired authority [1.0.1] — keeps the clients' `ca.crt` where possible.
- Login lock that cannot lock out an administrator [1.0.1] — owner decision on the lock design first.
- Trusted proxy for the registration limit [1.0.1] — a new setting, small.
- Trusted certificates (a list of `caCertificate` files for the plugin) [1.0.1] — builds on REQ-105.

Depends on: the 0.6.3 certificate checks (the form and the renewal rely on the CA behaviour).

## 0.7.1 (patch): packaging and clean-machine checks

Goal: the downloads and the README steps work on a clean machine, and the first release path is proven.

- Clean-machine run of the README steps, and the automated README check in CI — the steps must be run before users follow them.
- Full Docker image build and container build context (Dockerfile, `.dockerignore`) — the image must include the changelog, the splash picture and the release notes.
- First registry push check (GitHub Container Registry) — run at the first `v*` tag after this batch.
- Browser specs run (`tests/browser/splash.spec.js`, `tests/browser/pages.spec.js`) — before the next release.
- Release notes before the tag — the clean-up must keep the splash picture source.

Depends on: 0.6.2 (CI green), so the README check can run in CI.

## 0.8.0 (minor): what teams analyse

Goal: more of the calls and routes that teams write are checked at build time.

- Camel YAML DSL routes [1.0.1] — new analysis, a fixture project first.
- Other Camel components beyond `camel-http` [camel-ahc in 1.0.1] — the first candidate is chosen by the owner.
- Spring Boot 4 with Camel 4.19 and later on a real project — verify on Spring Boot 4 with JDK 21.
- Camel default HTTP method (`POST` or `GET`) — confirm on real calls; correct the analysis if it differs.
- Path parameters compared by name — the user documentation changes with it.
- Shallow constant propagation deeper than 3 — measure the unresolved calls on a real project first.
- Typed bodies for OkHttp and WebClient; list and map configuration properties; enum, nullability and cookie comparison.

Depends on: none for the Camel items; the Spring Boot 4 item needs the 0.7.1 README and CI checks.

## 0.9.0 (minor): service and map management

Goal: writers and administrators manage services and history with less work.

- Delete a single service and self-move by writers — owner decision first (who may move or delete).
- Map folding for crowded maps — after the owner decides the map size limit.
- Fault start and end times — owner decision first (whether to keep the times).
- Republished version with a changed definition [1.0.1] — owner decision first (refuse or allow with a new number).
- Favicon — owner decision on the icon design.
- Outage declaration over MCP [1.0.1] — small addition to the existing endpoint.

Depends on: the owner decisions listed; no code dependency on 0.8.0.

## Later (owner decisions first, no batch yet)

- Retention of the audit history, the archive, verification runs and the Cassandra `core` partition — one retention rule, owner decision first.
- Key-value backfill alignment, contention on the shared records, DynamoDB billing mode — owner decisions first.
- Single sign-on, custom roles, two-factor sign-in, password policy beyond length, e-mail confirmation, sign-in for REST reads — owner decisions first; they change the access model.
- OCSP stapling, automatic certificate issuance, mutual TLS for pipelines — security features after the certificate batches.
- Spring Boot 2.x, Gradle [1.0.1], Kotlin [1.0.1], Camel 3 [1.0.1], JDK HTTP client and Jersey, HttpClient async and HttpClient 4, other protocols — new analysis scope.
- Container: multi-architecture images, other registries, Maven Central set-up, signed macOS app, Windows signing, double-click start per platform.
- Performance and size: Cargo features per database engine, one TLS crypto provider, splash picture size, size and build time at release.

## Dependencies between batches

- 0.6.2 comes first: it makes CI check every later change.
- 0.6.3 before 0.7.0: the certificate form and the renewal rely on the browser and key checks.
- 0.7.1 after 0.6.2: the README check runs in CI.
- 0.8.0 and 0.9.0 are independent of each other; each waits for its owner decisions.
