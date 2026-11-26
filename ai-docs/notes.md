# Documentation notes (AI)

## Index of managed docs

- README.md — stub with badges, what/installation/usage, latest changes, known limitations, licence, poem
- docs/changelog.md — entries per version, newest first
- docs/roadmap.md — future work by area (PM rewrites it at release, writes docs/roadmap_tasks.md)
- docs/workflow.md — workflow description (no change in 0.0.1 so far)
- docs/business.md, docs/business-broker.md, docs/business-plugin.md, docs/business-verification.md — owned by the product-manager; the index is ai-docs/business.md (checked against doc-index.sh on 0.0.1: line ranges correct)
- docs/architecture.md, docs/architecture-broker.md, docs/architecture-plugin.md, docs/architecture-security.md, docs/architecture-quality.md — owned by the architect; the index is ai-docs/architecture.md

## Poem and README

- Last README poem: 2026-11-26 (first poem, 0.0.1, "### Ode to the creator"). Rewritten only by /release POEM.
- Latest changes: 0.0.1 (first version, user-facing) — README Latest changes lists it; no release published yet.
- README usage section (0.0.1 code): broker run, tokens, plugin, @ContractProvider, externalSwaggers precedence, positional path parameters.

## Release hand-off: known limitations

Current list (from the README, to be cleaned at RELEASE-CLEAN; the README list was extended at 0.0.1 code with the positional-path, POM-precedence, external-provider, verify/publish, meta-annotation, comparison, Kotlin, pagination, retention, health-route and header-timeout limits):
- Static analysis cannot see values computed only at runtime; reported as unresolved (business, REQ-028, 0.0.1).
- Strict defaults can block a build on an external provider until declared or given a Swagger file (business, REQ-018/REQ-019, 0.0.1).
- Only Spring Boot 3.x or later projects are analysed; Spring Boot 4 not tested yet (REQ-017, 0.0.1).
- A leaked team token can write for that team's services until revoked (REQ-030, 0.0.1).
- Last publish wins: a version can change without a new version number (REQ-008, 0.0.1).
- Path template parameters are compared by position, not by name (architecture, 0.0.1); to be stated in the user documentation.
- Constant propagation is shallow (depth 3): some URL constructions are reported as unresolved (architecture risk, 0.0.1).

## Consistency checks

- 0.0.1 business part: scripts/docs-check.sh clean except README poem (fixed by writing it); doc-index line ranges in ai-docs/business.md match scripts/doc-index.sh.
- 0.0.1 architecture part: docs-check clean; REQ-009, REQ-015 and REQ-032 cross-references in docs/architecture*.md match docs/business*.md. Architecture sub-documents were not read in full by the documenter.
- Cargo.toml rust-version = "1.100" looks like a placeholder; README badge follows it. Owner: principal-engineer (not changed here).

## Open items

- rust-version "1.100" to confirm (Cargo.toml looks like a placeholder; README badge follows it; owner principal-engineer).
- Roadmap items added at 0.0.1 code from the Principal Engineer's future work; the Product Manager prioritises them at release.

## Development log

- 0.0.1 business (2026-11-26): README created (stub replaced), roadmap written, changelog 0.0.1 grouped, docs/business*.md indexed.
- 0.0.1 architecture (2026-11-26): changelog bullet added, roadmap reworked by area with the architecture future work (Features, Verification, Packaging, Security, Quality), known limitations extended for the hand-off.
- 0.0.1 close (2026-11-26 08:31 +0000): README Installation rewritten to "nothing released, build from source" (cargo build --release, mvn -f java/pom.xml install); Usage checked against src/config.rs, java poms and Mojo parameters (admin team add step and local install added); changelog Changed bullet; docs-check ok, version consistent.
- 0.0.1 code (2026-11-26 08:29 +0000): version already 0.0.1; changelog code bullet added and "planned" wording fixed; coverage badges set to 98.2% (Rust) and 92.9% (Java); roadmap got the code future work (no duplicates); README rewritten for the implemented features (usage, plugin, tokens, POM precedence, positional path parameters, limitations, latest changes).
