# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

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
