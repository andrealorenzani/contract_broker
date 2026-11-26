# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 0.1.1 — 2026-11-26 21:30 +0000
### Fixed
- Continuous integration: the Java job no longer fails when Maven Central rate-limits downloads (HTTP 429). It restores and saves the Maven dependency cache more robustly, tries Google's mirror of Maven Central before Central (CI only; plugin users are not affected) and retries refused downloads more often. Not user-facing; details in `docs/code.md`, "Maven downloads in CI".
- Quality: feature coverage 45/45, line coverage 98.1% (Rust) and 92.9% (Java), unchanged.

## 0.1.0 — 2026-11-26 21:05 +0000
### Added
- Business requirements for the second version (REQ-033 to REQ-045): accounts with four roles (`untrusted`, `reader`, `writer`, `admin`), registration and an initial administrator; a configuration page for every runtime setting; a container image published to the GitHub Container Registry. The web page needs a sign-in, the REST API stays open to reads, and each team keeps one write token (REQ-030). The broker serves HTTPS itself when given a certificate and key; without them it serves plain HTTP on a loopback address only, and credentials are never sent in clear (REQ-043 to REQ-045). Documented in `docs/business.md`, `docs/business-access.md`, `docs/business-broker.md`, `docs/business-ui.md`.
- Architecture for the second version: accounts and sign-in, the configuration page and its administration API, transport and TLS, and the container image, each in its own sub-document (`docs/architecture-accounts.md`, `docs/architecture-config-page.md`, `docs/architecture-transport.md`, `docs/architecture-container.md`), with the security, quality and broker documents updated and the decisions ADR-041 to ADR-062.
- Broker code for the second version: accounts and sign-in with the four roles, the configuration page at `/config` with its JSON API under `/api/v1/admin`, the initial administrator `admin` created at start-up, and the command-line commands `admin user list|role|enable|disable|set-password`.
- HTTPS served by the broker with a certificate and key (TLS 1.3 only, HSTS, 30-second header timeout); the session cookie is always `Secure`.
- Container image: `Dockerfile` (distroless non-root runtime) and a CI job that publishes it to the GitHub Container Registry on `v*` tags.
- Quality: feature coverage 45/45, line coverage 98.1% (Rust) and 92.9% (Java).

### Changed
- Web data pages need a sign-in with a role of `reader` or higher; plain HTTP is served only on a loopback address.
- README reduced to what the project is, installation, usage with examples, documentation and licence; usage details, known limitations and latest changes moved to [usage details](usage.md).

### Removed
- The `CONTRACTBROKER_SECURE_COOKIES` setting: the session cookie is always `Secure`.

## 0.0.1 — 2026-11-26 00:51 +0000
### Added
- Business requirements REQ-001 to REQ-032 (all implemented) in `docs/business.md` and its sub-documents: broker, Maven plugin, verification.
- Architecture written for the first version (`docs/architecture.md` and its sub-documents: broker, Maven plugin, security, quality and dependencies), with the design and the main decisions.
- Code: the broker in Rust (REST API, read-only web page, PostgreSQL storage, team tokens, administration command) and the Maven plugin in Java (`contract-annotations`, `contract-core`, `contract-broker-client`, `contract-analysis`, `contract-maven-plugin`); feature coverage 32/32, line coverage 98.2% (Rust) and 92.9% (Java).
- README and roadmap written for the first version.

### Changed
- README installation says that nothing is released or published yet and describes the build from source (`cargo build --release`, `mvn -f java/pom.xml install`); usage commands, settings, Maven coordinates, goals and environment variables were checked against the code.

### Workflow
- Quality gates, versioning, CI and release artefacts extended to the Java part.
