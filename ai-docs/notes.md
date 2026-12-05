# Documentation notes (AI)

## Index of managed docs

- README.md — badges, what the project is, installation, usage with snippets, documentation links, licence and poem
- docs/usage.md — usage details, broker options, plugin settings, known limitations, latest changes (moved from README at 0.1.0)
- docs/changelog.md — entries per version, newest first
- docs/roadmap.md — future work by area (PM rewrites it at release, writes docs/roadmap_tasks.md)
- docs/workflow.md — workflow description (no change in 0.1.0 so far)
- docs/business.md, docs/business-broker.md, docs/business-plugin.md, docs/business-verification.md, docs/business-access.md, docs/business-ui.md — owned by the product-manager; the index is ai-docs/business.md (line ranges checked with scripts/doc-index.sh at 0.1.0: match)
- docs/architecture.md, docs/architecture-broker.md, docs/architecture-plugin.md, docs/architecture-security.md, docs/architecture-quality.md, docs/architecture-accounts.md, docs/architecture-config-page.md, docs/architecture-transport.md, docs/architecture-container.md, docs/architecture-start.md, docs/architecture-map.md, docs/architecture-distribution.md, docs/architecture-storage.md, docs/architecture-outage.md, docs/architecture-history.md — owned by the architect; the index is ai-docs/architecture.md (0.1.0 sub-documents added, not yet indexed by line range at the architecture part)

## Poem and README

- Last README poem: 2026-11-26 (first poem, 0.0.1, "### Ode to the creator"), unchanged at 0.1.0. Rewritten only by /release POEM.
- README sections at 0.1.0: What the project is, Installation, Usage (snippets), Documentation, Licence (with the poem). Latest changes and known limitations are in docs/usage.md.
- Latest changes: only in docs/usage.md (0.2.0, 0.1.0, 0.0.1). README has no Latest changes and no Example section (user request at 0.2.0 correction): README keeps What, Installation, Usage (with the example paragraph), Documentation (links to example/README.md), Licence and the poem. AGENTS rule 5 asks for Latest changes in README; the user's 0.2.0 correction overrides it: open for the user to decide at RELEASE-CLEAN.
- README sections at 0.2.0: What the project is, Installation, Usage, Documentation, Licence (with the poem).

## Release hand-off: known limitations

Current list (from docs/usage.md, to be cleaned at RELEASE-CLEAN; the list was extended at 0.0.1 code with the positional-path, POM-precedence, external-provider, verify/publish, meta-annotation, comparison, Kotlin, pagination, retention, health-route and header-timeout limits):
- Static analysis cannot see values computed only at runtime; reported as unresolved (business, REQ-028, 0.0.1).
- Strict defaults can block a build on an external provider until declared or given a Swagger file (business, REQ-018/REQ-019, 0.0.1).
- Only Spring Boot 3.x or later projects are analysed; Spring Boot 4 not tested yet (REQ-017, 0.0.1).
- A leaked team token can write for that team's services until revoked (REQ-030, 0.0.1).
- Last publish wins: a version can change without a new version number (REQ-008, 0.0.1).
- Path template parameters are compared by position, not by name (architecture, 0.0.1); stated in docs/usage.md.
- Constant propagation is shallow (depth 3): some URL constructions are reported as unresolved (architecture risk, 0.0.1).

## Consistency checks

- 0.1.0 business part: docs-check ok; PM index ranges match doc-index.sh; new docs/usage.md is not a sub-document (name without a hyphen area) so it needs no area index.
- 0.1.0 business part: the business docs state that REQ-033 to REQ-042 are planned; the README and usage.md describe only what is implemented (0.0.1 behaviour). Revisit at the code part.
- 0.1.0: README badges added for axum 0.8.9, sqlx 0.9.1, tokio 1.54.1, askama 0.16.1, clap 4.6.10 (main dependencies of Cargo.toml). Java main libraries have no badge yet (not required by the rule for Cargo.toml only).
- Cargo.toml rust-version = "1.100" looks like a placeholder; README badge follows it. Owner: principal-engineer (not changed here).
- Business sub-doc docs/business-access.md states the initial password `password` in clear (REQ-038). Public documentation of a default credential: flagged to the product-manager and to the architect; not changed here.

## Open items

- rust-version "1.100" to confirm (owner principal-engineer).
- Roadmap items delivered by the 0.1.0 code and removed: administrator accounts, container image, header read timeout, remote administration API. The "One write token per team, wording" open item was removed at 0.1.0 (wording decided by the user in REQ-030).
- Known limitations hand-off: the list above is the 0.0.1 one; at RELEASE-CLEAN take the "Known limitations" of docs/usage.md (updated at 0.1.0 code) instead.
- 0.1.0 code part: the TLS/HSTS/cookie, container and accounts limitations are in docs/usage.md; the "Tests for the header timeout and TLS 1.2 refusal" roadmap item asks to confirm the tests.
- Roadmap: "Single sign-on" item rewritten at 0.1.0 (merged the postponed SSO and the business SSO item).
- The changelog 0.1.0 bullet for the business part is one line for REQ-033 to REQ-042; split it at the code part into Added/Changed/Fixed as the code lands.

- 0.1.0 architecture part (open, for the PM): docs/business-access.md REQ-038 says the initial password must be changed at first sign-in but does not state the 12-character exemption; docs/architecture-accounts.md exempts `password` from the 12-character policy until changed. Business to state it or architecture to drop it (owner product-manager / architect).
- 0.1.0 architecture part: roadmap updated (registration rate limit, certificate issuance and reload, near-expiry warning, OCSP stapling, plugin CA file, container health check, digest pinning, JavaScript test, Safari check; Not planned: self-signed certificate for trials).
- 0.1.0 architecture part: docs-check ok, version consistent; ADR-041 to ADR-062 referenced; no other inconsistency found in architecture-transport, architecture.md, architecture-security.md (read in full or grep-checked against REQ-038, REQ-043 to REQ-045).

## Development log

- 0.0.1 business (2026-11-26): README created (stub replaced), roadmap written, changelog 0.0.1 grouped, docs/business*.md indexed.
- 0.0.1 architecture (2026-11-26): changelog bullet added, roadmap reworked by area with the architecture future work, known limitations extended for the hand-off.
- 0.0.1 close (2026-11-26 08:31 +0000): README Installation rewritten to "nothing released, build from source"; Usage checked against the code; changelog Changed bullet; docs-check ok, version consistent.
- 0.0.1 code (2026-11-26 08:29 +0000): coverage badges 98.2% (Rust) and 92.9% (Java); roadmap got the code future work; README rewritten for the implemented features.
- 0.1.0 business (2026-11-26 19:32 +0000): version set to 0.1.0; changelog 0.1.0 entry (Added, Changed); README reduced (What, Installation, Usage with snippets, Documentation, Licence + poem), Latest changes and known limitations moved to docs/usage.md; roadmap gets the 0.1.0 future work (SSO merged, custom roles, REST read sign-in, audit log, e-mail confirmation, two-factor, password policy, login rate limit, other registries, multi-architecture); docs-check ok, version consistent.
- 0.1.0 architecture part (2026-11-26 20:33 +0000): changelog 0.1.0 business bullet extended to REQ-045 and architecture bullet added; roadmap got the architecture and business future work with a Not planned section; docs-check ok, version consistent.
- 0.1.0 code part (2026-11-26 21:07 +0000): badges 98.1% (Rust) and 92.9% (Java); changelog 0.1.0 code bullets and Removed group; README reduced to the five requested sections (poem kept, Latest changes in usage.md); docs/usage.md rewritten for HTTPS, accounts, page, container, commands and headers; roadmap: 4 delivered items removed, 5 added, pagination extended; docs-check run.
- 0.1.0 close (2026-11-26 21:07 +0000): README checked (badges 98.1% and 92.9% match the code report, five sections, poem unchanged, no AI/workflow terms, no Latest changes by user request); docs/usage.md headings and changelog 0.1.0 entry checked; docs-check ok, version consistent; no roadmap change.
- 0.1.1 code and close (2026-11-26 21:30 +0000): CI Maven-download fix (not user-facing); changelog 0.1.1 Fixed entry; roadmap got 4 CI items (confirm first run, container job depends on Java job, cache growth, actionlint) in Packaging and Quality; badges rewritten 98.1% and 92.9% (unchanged); README unchanged (no user-facing change); docs-check ok, version consistent.
- 0.2.0 business (2026-12-05 11:07 +0000): version set to 0.2.0; changelog 0.2.0 entry (Added REQ-046 to REQ-061, Changed); roadmap got 7 future work items (Features, Packaging, Security); docs-check ok, version consistent; README unchanged (no user-facing change delivered yet).
- 0.2.0 architecture (2026-12-05 11:20 +0000): changelog 0.2.0 Added bullet for the architecture documents (start, map, distribution); roadmap got fault history, map size, macOS signing, Windows SmartScreen, Mac and browser check, scripted example run; Maven Central set-up item detailed; JavaScript test item extended to the map; docs-check ok, version consistent; new architecture docs not yet in ai-docs/architecture.md index (owner architect).
- 0.2.0 code (2026-12-05 12:05 +0000): badges 96.7% (Rust) and 92.9% (Java); changelog 0.2.0 code bullet (Added, REQ-046 to REQ-061 implemented) and Quality line; README: double-click start, aliases, map, example paragraph linking example/; docs/usage.md: launcher, aliases, map and faults sections and 0.2.0 known limitations; roadmap: 4 items added (Features, Security), Maven Central, map response time and manual checks items updated, batch item removed; docs-check ok, version consistent.
- 0.2.0 code open items: README Latest changes question: resolved by the 0.2.0 correction (README has none, see Poem and README); example/ is untracked in git and holds target/ build output (owner principal-engineer, check git-ignore before commit).
- 0.2.0 close (2026-12-05 12:06 +0000): README Rust coverage badge 98.1% -> 96.7% (Java 92.9% unchanged); Latest changes section added (0.1.0, 0.0.1; 0.1.1 is CI-only, 0.2.0 has no delivered user-facing change yet) and the Older changes link; Example section and Documentation link to example/README.md added (example/ is untracked, new in 0.2.0); poem unchanged; docs-check ok, version consistent. Reverses the 0.1.0 decision to keep Latest changes out of README, as AGENTS rule 5 requires.
- 0.2.0 close, open: ai-docs/architecture.md (~line 129) says the status route returns full database details to everyone; architect's file, reported only.
- 0.2.0 close correction (2026-12-05): user asked to remove Latest changes and the Example section from README (example paragraph merged into Usage, Documentation link kept); 0.2.0 entry added at the top of docs/usage.md Latest changes (by version, no date, user-facing summary). README poem unchanged.
- 0.3.0 business (2026-12-05 19:20 +0000): version set to 0.3.0; changelog 0.3.0 entry (Added REQ-062 to REQ-070, planned); roadmap got 3 Features items (outage declaration over MCP, moving data between engines, audit history retention); business-map Decisions: "(MINOR, REQ-066)" replaced by "(REQ-066)"; docs-check ok, version consistent; README only the version badge changed by version.sh (no user-facing change delivered).
- 0.3.0 open, for the PM and the code part: docs/business.md Parts still says the broker stores data in PostgreSQL (true until 0.2.0; update when REQ-062 is implemented); roadmap "Fault history" is covered by the planned REQ-069 and must be removed when REQ-069 is delivered; "large scope" risk of 0.3.0 noted by the PM, not in the roadmap (owner product-manager); the in-memory data-loss note goes to the release hand-off known limitations at RELEASE-CLEAN (docs/business-storage.md already states it).
- 0.3.0 architecture (2026-12-05 19:34 +0000): changelog 0.3.0 Architecture bullet (separate from the business bullet); roadmap got Quality items (Docker for the Rust coverage gate, licence and advisory check of the new dependencies, size and build time at release) and Features items (Redis cluster, DynamoDB billing mode, outage reports by monitoring tools); docs/architecture-storage.md: one forbidden reference to ai-docs replaced by a neutral sentence (docs-check had failed); docs-check ok, version consistent; README unchanged (no user-facing change delivered).
- 0.3.0 architecture open, for the release consolidation: docs/architecture-security.md (lines ~33 and ~51) still says database credentials come only from the environment, but the settings file holds the database password since 0.2.0 (owner architect; the Documenter did not fix it, per the hand-off); docs/architecture.md index does list the new 0.3.0 documents with line ranges not yet refreshed (ai-docs/architecture.md index, owner architect).
- 0.3.0 code and close (2026-12-05 21:10 +0000): badges 96.6% (Rust) and 92.9% (Java); changelog 0.3.0 Added code bullet (REQ-062 to REQ-071, delivers fault history), Security (TLS rule) and Changed (upgrade impact, quality 71/71); business and architecture 0.3.0 bullets say built, not planned; docs/business-storage.md REQ-071 wording fixed; docs/architecture-outage.md and docs/architecture-history.md: "planned" removed from the titles; README: database choice, TLS note in the HTTPS and container paragraphs, outage and history paragraph; docs/usage.md: database options and opt-out row, Database engines, Outages and history sections, 0.3.0 known limitations, Latest changes 0.3.0, 0.2.0, 0.1.0 (0.0.1 dropped); roadmap: fault history removed, 11 items added (Features, Security, Packaging, Quality); docs-check ok, version consistent.
- 0.3.0 open: README has no Latest changes section (0.2.0 user correction kept; AGENTS rule 5 still asks for it; the list lives in docs/usage.md); the Interaction map section of docs/usage.md does not yet mention outages (the new Outages and history section does).
- 0.3.0 close (2026-12-05 21:07 +0000): version already 0.3.0 and version.sh check consistent; docs-check ok; README re-read: badges 96.6% and 92.9% match the code report, Installation and Usage match 0.3.0, no AI/workflow terms, no Latest changes (user correction kept), poem unchanged; no file changed in this part.
