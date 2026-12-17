# Architecture notes (AI, owner: architect)

Version 1.2.2 released with this release (RELEASE step 2.4 done: module architecture verified, notes and human docs compacted). Current development 2.0.1 (plan open: Flutter apps, REQ-196 to REQ-206, REQ-203, REQ-204; plan in `ai-docs/architecture-plan-2.0.1.md`, split into Part A and Part B there). This file is the index, the status, the verification, the open questions, the decisions summary, NFR, crates, risks, future work and the component map. Decisions: `ai-docs/architecture-adr.md` (ADR-001 to ADR-260; superseded ADRs as one line with the replacement). Next free ADR: ADR-274. Development 2.1.0 (PLAN done: REQ-207 to REQ-223; plan `ai-docs/architecture-plan-2.1.0.md`; ADR-261 to ADR-273).

## Index

### Sub-documents (ai-docs)

- ai-docs/architecture-adr.md — ADR-001 to ADR-273 (context, choice, alternatives, reason); grep `^- ADR-NNN`.
- ai-docs/architecture-plan-2.1.0.md — the plan of 2.1.0 (fit and split of five areas, components, data flow, decisions in short, NFR, security, tests per REQ, ordered steps for the PE, risks, future work); archived in the release snapshot after its release.
- ai-docs/architecture-plan-2.0.1.md — the plan of 2.0.1 (fit and split, components, data flow, analysis, comparison, build and CI, NFR, tests per REQ, security, steps); archived in the latest `releases/<version> - <name>/docs/ai-docs/` after its release; no per-plan line after that.
- ai-docs/architecture-plan-1.0.1.md, architecture-plan-1.1.0.md, architecture-plan-1.2.0.md, architecture-plan-1.2.1.md — the plans of the 1.x line (steps, tests per REQ, NFR, risks; their decisions are in the ADRs). Archived by the command in the latest `releases/<version> - <name>/docs/ai-docs/` after the release snapshot (step 4); no per-plan line here.

### Human docs (managed; `scripts/doc-index.sh docs/architecture*.md`)

- docs/architecture.md § Architecture — L1-11 (11 lines)
- docs/architecture.md § Component map — L12-34 (23 lines)
- docs/architecture.md § Sub-documents — L35-72 (38 lines)
- docs/architecture.md § Main technical decisions — L73-107 (35 lines)
- docs/architecture-accounts.md § Architecture: accounts and sign-in (0.1.0) — L1-4 (4 lines)
- docs/architecture-accounts.md § Components — L5-14 (10 lines)
- docs/architecture-accounts.md § Users and roles — L15-21 (7 lines)
- docs/architecture-accounts.md § Passwords — L22-29 (8 lines)
- docs/architecture-accounts.md § Sign-in and sessions — L30-40 (11 lines)
- docs/architecture-accounts.md § Forced password change — L41-45 (5 lines)
- docs/architecture-accounts.md § Last administrator — L46-50 (5 lines)
- docs/architecture-accounts.md § Initial administrator — L51-57 (7 lines)
- docs/architecture-accounts.md § Registration — L58-62 (5 lines)
- docs/architecture-accounts.md § Decisions — L63-69 (7 lines)
- docs/architecture-accounts.md § Known limitations — L70-74 (5 lines)
- docs/architecture-broker.md § Architecture: broker — L1-4 (4 lines)
- docs/architecture-broker.md § Components — L5-26 (22 lines)
- docs/architecture-broker.md § Data flow of a write — L27-34 (8 lines)
- docs/architecture-broker.md § Data model (PostgreSQL, migrations embedded in the binary) — L35-49 (15 lines)
- docs/architecture-broker.md § REST API (JSON, base path `/api/v1`) — L50-74 (25 lines)
- docs/architecture-broker.md § Web pages (REQ-007) — L75-78 (4 lines)
- docs/architecture-broker.md § Administration (command line, kept) — L79-86 (8 lines)
- docs/architecture-broker.md § Non-functional points of the broker — L87-95 (9 lines)
- docs/architecture-broker.md § Decisions — L96-108 (13 lines)
- docs/architecture-build-tools.md § Architecture: Gradle plugin and Kotlin (1.0.1) — L1-4 (4 lines)
- docs/architecture-build-tools.md § Modules (in `java/`, built by Maven) — L5-14 (10 lines)
- docs/architecture-build-tools.md § Gradle (REQ-164) — L15-24 (10 lines)
- docs/architecture-build-tools.md § Kotlin (REQ-165) — L25-30 (6 lines)
- docs/architecture-build-tools.md § Tests — L31-37 (7 lines)
- docs/architecture-build-tools.md § Limits — L38-42 (5 lines)
- docs/architecture-camel.md § Architecture: standalone Camel 4 and Camel XML routes (0.6.0) — L1-4 (4 lines)
- docs/architecture-camel.md § Which projects the plugin accepts (REQ-017, REQ-130) — L5-19 (15 lines)
- docs/architecture-camel.md § Standalone Camel 4 (REQ-127) — L20-25 (6 lines)
- docs/architecture-camel.md § Camel routes in XML (REQ-128) — L26-34 (9 lines)
- docs/architecture-camel.md § Provider of an XML route (REQ-129) — L35-43 (9 lines)
- docs/architecture-camel.md § Decisions (0.6.0) — L44-49 (6 lines)
- docs/architecture-camel.md § Limits — L50-55 (6 lines)
- docs/architecture-camel.md § 1.0.1: YAML, Camel 3 and camel-ahc — L56-64 (9 lines)
- docs/architecture-camel.md § Response types of the HTTP libraries (1.1.0) — L65-67 (3 lines)
- docs/architecture-certificate.md § Architecture: local certificate command (0.6.1) — L1-4 (4 lines)
- docs/architecture-certificate.md § What the command makes — L5-19 (15 lines)
- docs/architecture-certificate.md § The command — L20-37 (18 lines)
- docs/architecture-certificate.md § Renewal (`--force`) — L38-43 (6 lines)
- docs/architecture-certificate.md § 1.0.1: the configuration page — L44-51 (8 lines)
- docs/architecture-certificate.md § The certificates — L52-60 (9 lines)
- docs/architecture-certificate.md § Use by `serve` — L61-67 (7 lines)
- docs/architecture-certificate.md § 2.1.0: form fields, upload, chain status — L68-74 (7 lines)
- docs/architecture-certificate.md § Components — L75-82 (8 lines)
- docs/architecture-certificate.md § Decisions — L83-90 (8 lines)
- docs/architecture-certificate.md § Tests — L91-99 (9 lines)
- docs/architecture-certificate.md § Limits — L100-104 (5 lines)
- docs/architecture-config-page.md § Architecture: configuration page and admin API (0.1.0) — L1-4 (4 lines)
- docs/architecture-config-page.md § Pages — L5-15 (11 lines)
- docs/architecture-config-page.md § JSON API (base `/api/v1`, session cookie, no bearer token) — L16-41 (26 lines)
- docs/architecture-config-page.md § Rights — L42-53 (12 lines)
- docs/architecture-config-page.md § Start-up settings — L54-57 (4 lines)
- docs/architecture-config-page.md § Command line (kept) — L58-61 (4 lines)
- docs/architecture-config-page.md § Decisions — L62-70 (9 lines)
- docs/architecture-config-page.md § Known limitations — L71-74 (4 lines)
- docs/architecture-container.md § Architecture: container image (0.1.0) — L1-4 (4 lines)
- docs/architecture-container.md § Build — L5-12 (8 lines)
- docs/architecture-container.md § Certificate and key — L13-20 (8 lines)
- docs/architecture-container.md § Settings and secrets — L21-25 (5 lines)
- docs/architecture-container.md § Publication — L26-33 (8 lines)
- docs/architecture-container.md § Decisions — L34-41 (8 lines)
- docs/architecture-container.md § Known limitations — L42-47 (6 lines)
- docs/architecture-distribution.md § Architecture: example and Maven Central (0.2.0) — L1-4 (4 lines)
- docs/architecture-distribution.md § Example (`example/`) — L5-12 (8 lines)
- docs/architecture-distribution.md § Maven Central — L13-25 (13 lines)
- docs/architecture-distribution.md § What the owner must set up before the first release that publishes — L26-35 (10 lines)
- docs/architecture-distribution.md § Pipeline (ADR-080) — L36-41 (6 lines)
- docs/architecture-distribution.md § Decisions — L42-48 (7 lines)
- docs/architecture-distribution.md § Known limitations — L49-54 (6 lines)
- docs/architecture-distribution.md § Examples and image (1.1.0) — L55-58 (4 lines)
- docs/architecture-external.md § Architecture: external APIs in bulk (1.2.0) — L1-4 (4 lines)
- docs/architecture-external.md § Build side: undeclared providers and folders (REQ-188) — L5-17 (13 lines)
- docs/architecture-external.md § Browser side: `Add external API` (REQ-193) — L18-31 (14 lines)
- docs/architecture-external.md § Swagger 2.0 converter (ADR-236) — L32-38 (7 lines)
- docs/architecture-external.md § Security — L39-46 (8 lines)
- docs/architecture-external.md § Limits (1.2.0, assumptions) — L47-51 (5 lines)
- docs/architecture-hardening.md § Architecture: hardening and quality (0.4.1) — L1-4 (4 lines)
- docs/architecture-hardening.md § Approach — L5-12 (8 lines)
- docs/architecture-hardening.md § Components — L13-28 (16 lines)
- docs/architecture-hardening.md § Data flow of the new checks — L29-36 (8 lines)
- docs/architecture-hardening.md § Security model (changes) — L37-44 (8 lines)
- docs/architecture-hardening.md § Performance and reliability targets — L45-59 (15 lines)
- docs/architecture-hardening.md § Build and delivery — L60-65 (6 lines)
- docs/architecture-hardening.md § Dependencies added in 0.4.1 — L66-80 (15 lines)
- docs/architecture-hardening.md § Postponed and deviations — L81-86 (6 lines)
- docs/architecture-hardening.md § Known limits after 0.4.1 — L87-93 (7 lines)
- docs/architecture-hardening.md § 1.0.1: sign-in limits, trusted proxies, set-up token — L94-103 (10 lines)
- docs/architecture-hardening.md § Security checks (1.1.0) — L104-112 (9 lines)
- docs/architecture-history.md § Architecture: audit history (0.3.0) — L1-4 (4 lines)
- docs/architecture-history.md § Outage history (REQ-069) — L5-12 (8 lines)
- docs/architecture-history.md § Broken contracts (REQ-070) — L13-18 (6 lines)
- docs/architecture-history.md § Paging — L19-23 (5 lines)
- docs/architecture-history.md § Limits — L24-29 (6 lines)
- docs/architecture-history.md § Decisions — L30-33 (4 lines)
- docs/architecture-libraries.md § Architecture: Apache Camel, Apache HttpClient 5 and Retrofit (0.5.0) — L1-4 (4 lines)
- docs/architecture-libraries.md § Apache Camel 4 (REQ-116 to REQ-119, REQ-122) — L5-14 (10 lines)
- docs/architecture-libraries.md § Apache HttpClient 5, classic API (REQ-120) — L15-21 (7 lines)
- docs/architecture-libraries.md § Retrofit (REQ-121) — L22-28 (7 lines)
- docs/architecture-libraries.md § Decisions (0.5.0) — L29-35 (7 lines)
- docs/architecture-libraries.md § Security — L36-42 (7 lines)
- docs/architecture-libraries.md § Limits — L43-48 (6 lines)
- docs/architecture-listeners.md § Architecture: listeners (0.6.1: HTTPS everywhere, plain HTTP only on 127.0.0.1) — L1-4 (4 lines)
- docs/architecture-listeners.md § Listeners — L5-11 (7 lines)
- docs/architecture-listeners.md § Peer rule for the loopback plain listener (ADR-171) — L12-19 (8 lines)
- docs/architecture-listeners.md § Start-up checks (ADR-172) — L20-26 (7 lines)
- docs/architecture-listeners.md § Decisions — L27-33 (7 lines)
- docs/architecture-listeners.md § Limits — L34-37 (4 lines)
- docs/architecture-localhost.md § Architecture: local use on one machine (0.6.1) — L1-4 (4 lines)
- docs/architecture-localhost.md § Broker side — L5-11 (7 lines)
- docs/architecture-localhost.md § Local HTTPS steps — L12-19 (8 lines)
- docs/architecture-localhost.md § Maven plugin side (REQ-015, REQ-105, ADR-133, ADR-175) — L20-26 (7 lines)
- docs/architecture-localhost.md § Decorations — L27-30 (4 lines)
- docs/architecture-localhost.md § Launcher (unchanged) — L31-34 (4 lines)
- docs/architecture-localhost.md § Local stack (2.1.0, REQ-220, ADR-271) — L35-40 (6 lines)
- docs/architecture-localhost.md § Decisions (0.6.1) — L41-47 (7 lines)
- docs/architecture-localhost.md § Known limits — L48-55 (8 lines)
- docs/architecture-localhost.md § Security — L56-60 (5 lines)
- docs/architecture-map.md § Architecture: aliases, interaction map and faulty services (0.2.0) — L1-4 (4 lines)
- docs/architecture-map.md § Service aliases (REQ-053, REQ-054) — L5-12 (8 lines)
- docs/architecture-map.md § Interaction map (REQ-055) — L13-27 (15 lines)
- docs/architecture-map.md § Faulty services (REQ-056, REQ-057, REQ-058) — L28-38 (11 lines)
- docs/architecture-map.md § MCP endpoint (REQ-059) — L39-46 (8 lines)
- docs/architecture-map.md § REST additions (summary) — L47-58 (12 lines)
- docs/architecture-map.md § Data model additions (migration `0003`) — L59-64 (6 lines)
- docs/architecture-map.md § Non-functional targets (0.2.0, assumptions, not measured) — L65-71 (7 lines)
- docs/architecture-map.md § Security points — L72-78 (7 lines)
- docs/architecture-map.md § Components — L79-90 (12 lines)
- docs/architecture-map.md § Tests (for feature coverage) — L91-100 (10 lines)
- docs/architecture-map.md § Known limitations — L101-107 (7 lines)
- docs/architecture-map.md § 1.0.1: outage over MCP (REQ-166) — L108-112 (5 lines)
- docs/architecture-measures.md § Architecture: measured results — L1-4 (4 lines)
- docs/architecture-measures.md § Quality targets — L5-18 (14 lines)
- docs/architecture-measures.md § Concurrent writes — L19-28 (10 lines)
- docs/architecture-outage.md § Architecture: outages and severity (0.3.0) — L1-4 (4 lines)
- docs/architecture-outage.md § Declaring an outage — L5-13 (9 lines)
- docs/architecture-outage.md § The answer — L14-34 (21 lines)
- docs/architecture-outage.md § Severity — L35-42 (8 lines)
- docs/architecture-outage.md § Which calls count — L43-47 (5 lines)
- docs/architecture-outage.md § Limits — L48-53 (6 lines)
- docs/architecture-outage.md § Decisions — L54-58 (5 lines)
- docs/architecture-page.md § Architecture: project page and community documents (0.6.0) — L1-4 (4 lines)
- docs/architecture-page.md § Community documents — L5-13 (9 lines)
- docs/architecture-page.md § The project page — L14-29 (16 lines)
- docs/architecture-page.md § How the page is generated — L30-37 (8 lines)
- docs/architecture-page.md § Pictures (REQ-144) — L38-49 (12 lines)
- docs/architecture-page.md § Pages workflow — L50-56 (7 lines)
- docs/architecture-page.md § Tests — L57-62 (6 lines)
- docs/architecture-page.md § Decisions (0.6.0) — L63-69 (7 lines)
- docs/architecture-page.md § Security section (0.6.1, REQ-138; wording rewritten at 1.0.1: plain loopback HTTP off by default, ADR-190) — L70-74 (5 lines)
- docs/architecture-page.md § Limits — L75-80 (6 lines)
- docs/architecture-page.md § Generated tables (1.1.0) — L81-83 (3 lines)
- docs/architecture-paging.md § Architecture: paging of lists (1.2.0) — L1-4 (4 lines)
- docs/architecture-paging.md § REST lists (REQ-191) — L5-16 (12 lines)
- docs/architecture-paging.md § Lists of the configuration page (REQ-192) — L17-22 (6 lines)
- docs/architecture-paging.md § Limits and NFR (1.2.0, assumptions) — L23-28 (6 lines)
- docs/architecture-paging.md § Security — L29-32 (4 lines)
- docs/architecture-plugin.md § Architecture: Maven plugin — L1-4 (4 lines)
- docs/architecture-plugin.md § Modules — L5-16 (12 lines)
- docs/architecture-plugin.md § Analysis approach (bytecode, static) — L17-33 (17 lines)
- docs/architecture-plugin.md § Client definition (wire format, `schemaVersion` 1) — L34-37 (4 lines)
- docs/architecture-plugin.md § Publication goal (after the build, REQ-010, REQ-016) — L38-45 (8 lines)
- docs/architecture-plugin.md § External API files (REQ-009, REQ-019) — L46-51 (6 lines)
- docs/architecture-plugin.md § Verification goal (test time, REQ-018 to REQ-024, REQ-026) — L52-59 (8 lines)
- docs/architecture-plugin.md § Breaking-change rules (REQ-025), in `contract-core` — L60-63 (4 lines)
- docs/architecture-plugin.md § Configuration in the POM (REQ-015) — L64-67 (4 lines)
- docs/architecture-plugin.md § Decisions — L68-82 (15 lines)
- docs/architecture-plugin.md § Service alias (0.2.0; REQ-053, REQ-054) — L83-88 (6 lines)
- docs/architecture-plugin.md § Severity (0.3.0; REQ-068) — L89-96 (8 lines)
- docs/architecture-plugin.md § Risks and limits (for the roadmap) — L97-103 (7 lines)
- docs/architecture-plugin.md § 2.1.0: off unless enabled, in every plugin (REQ-218, ADR-265) — L104-113 (10 lines)
- docs/architecture-plugin.md § 1.0.1: shared runner, trust files, Gradle — L114-118 (5 lines)
- docs/architecture-quality.md § Architecture: quality and dependencies — L1-2 (2 lines)
- docs/architecture-quality.md § Non-functional targets (0.0.1) — L3-21 (19 lines)
- docs/architecture-quality.md § Testing approach — L22-28 (7 lines)
- docs/architecture-quality.md § Continuous integration — L29-32 (4 lines)
- docs/architecture-quality.md § Crate and library shortlist — L33-97 (65 lines)
- docs/architecture-quality.md § MSRV and toolchain — L98-102 (5 lines)
- docs/architecture-quality.md § Test determinism and Java coverage (1.1.0) — L103-107 (5 lines)
- docs/architecture-quality.md § Test suite speed and the default JDK (1.2.1) — L108-112 (5 lines)
- docs/architecture-removal.md § Architecture: team removal, reassignment and owner checks (0.4.0) — L1-4 (4 lines)
- docs/architecture-removal.md § Removing a team (REQ-081) — L5-15 (11 lines)
- docs/architecture-removal.md § Reassigning a service (REQ-082) — L16-22 (7 lines)
- docs/architecture-removal.md § Owner check and atomic writes (ADR-115) — L23-29 (7 lines)
- docs/architecture-removal.md § Key-value realisation (ADR-117, as built) — L30-37 (8 lines)
- docs/architecture-removal.md § How each engine does it — L38-48 (11 lines)
- docs/architecture-removal.md § Histories across removal (ADR-116) — L49-56 (8 lines)
- docs/architecture-removal.md § Limits, risks and NFR targets — L57-65 (9 lines)
- docs/architecture-removal.md § Departures from the first design (ADR-119, as built) — L66-72 (7 lines)
- docs/architecture-retention.md § Architecture: retention of verification runs and audit history (1.2.0) — L1-4 (4 lines)
- docs/architecture-retention.md § The summary of latest runs — L5-12 (8 lines)
- docs/architecture-retention.md § Settings — L13-18 (6 lines)
- docs/architecture-retention.md § The pass (REQ-189, REQ-190) — L19-26 (8 lines)
- docs/architecture-retention.md § Engines — L27-32 (6 lines)
- docs/architecture-retention.md § Limits and NFR (1.2.0, assumptions) — L33-37 (5 lines)
- docs/architecture-security.md § Architecture: security — L1-2 (2 lines)
- docs/architecture-security.md § Assets — L3-13 (11 lines)
- docs/architecture-security.md § Threat model (summary, STRIDE) — L14-42 (29 lines)
- docs/architecture-security.md § Controls in detail — L43-57 (15 lines)
- docs/architecture-security.md § Supply chain — L58-64 (7 lines)
- docs/architecture-security.md § Additions in 0.2.0 — L65-81 (17 lines)
- docs/architecture-security.md § Additions in 0.3.0 — L82-90 (9 lines)
- docs/architecture-security.md § Additions in 0.4.0 — L91-100 (10 lines)
- docs/architecture-security.md § Additions in 0.6.0 — L101-108 (8 lines)
- docs/architecture-security.md § Additions in 0.6.1 — L109-118 (10 lines)
- docs/architecture-security.md § Residual risks — L119-131 (13 lines)
- docs/architecture-service-page.md § Architecture: service page, verification runs and reference buttons (1.2.0) — L1-4 (4 lines)
- docs/architecture-service-page.md § Header badges (REQ-182) — L5-10 (6 lines)
- docs/architecture-service-page.md § Sections of the page (REQ-183 to REQ-186) — L11-19 (9 lines)
- docs/architecture-service-page.md § The runs page — L20-25 (6 lines)
- docs/architecture-service-page.md § API reference buttons (REQ-187) — L26-30 (5 lines)
- docs/architecture-service-page.md § Limits and NFR (1.2.0, assumptions) — L31-36 (6 lines)
- docs/architecture-splash.md § Architecture: splash screen (0.6.0) — L1-4 (4 lines)
- docs/architecture-splash.md § Assets embedded in the binary — L5-11 (7 lines)
- docs/architecture-splash.md § Changes text (build time) — L12-19 (8 lines)
- docs/architecture-splash.md § Display — L20-26 (7 lines)
- docs/architecture-splash.md § Once per browser per version — L27-35 (9 lines)
- docs/architecture-splash.md § Security — L36-41 (6 lines)
- docs/architecture-splash.md § Tests — L42-46 (5 lines)
- docs/architecture-splash.md § Decisions (0.6.0) — L47-54 (8 lines)
- docs/architecture-splash.md § README picture (2.0.1, planned) — L55-60 (6 lines)
- docs/architecture-splash.md § Limits — L61-65 (5 lines)
- docs/architecture-mobile.md § Architecture: Flutter apps (2.0.1, planned) — L1-4 (4 lines)
- docs/architecture-mobile.md § Components — L5-12 (8 lines)
- docs/architecture-mobile.md § How a check works — L13-19 (7 lines)
- docs/architecture-mobile.md § Static reading of the Dart code — L20-27 (8 lines)
- docs/architecture-mobile.md § Comparison rules — L28-31 (4 lines)
- docs/architecture-mobile.md § Decisions (2.0.1; ADR-243 to ADR-260 in the architecture notes) — L32-41 (10 lines)
- docs/architecture-mobile.md § Non-functional targets (assumptions, to measure) — L42-47 (6 lines)
- docs/architecture-mobile.md § Security — L48-54 (7 lines)
- docs/architecture-mobile.md § Dependencies (versions on pub.dev, 2026-12-10; to pin at development) — L55-63 (9 lines)
- docs/architecture-mobile.md § Tests — L64-72 (9 lines)
- docs/architecture-mobile.md § Limits (2.0.1) — L73-78 (6 lines)
- docs/architecture-start.md § Architecture: start, database set-up and settings (0.2.0) — L1-4 (4 lines)
- docs/architecture-start.md § Launch — L5-12 (8 lines)
- docs/architecture-start.md § Platforms — L13-22 (10 lines)
- docs/architecture-start.md § Database states — L23-28 (6 lines)
- docs/architecture-start.md § Database set-up (REQ-047, REQ-048) — L29-37 (9 lines)
- docs/architecture-start.md § Settings file and precedence (REQ-051, REQ-052) — L38-46 (9 lines)
- docs/architecture-start.md § Start-up settings in the interface (REQ-051) — L47-53 (7 lines)
- docs/architecture-start.md § Command line (REQ-050) — L54-60 (7 lines)
- docs/architecture-start.md § Security points — L61-68 (8 lines)
- docs/architecture-start.md § Non-functional targets (0.2.0, assumptions, not measured) — L69-75 (7 lines)
- docs/architecture-start.md § Components (Rust) — L76-87 (12 lines)
- docs/architecture-start.md § Tests (for feature coverage) — L88-98 (11 lines)
- docs/architecture-start.md § Known limitations — L99-105 (7 lines)
- docs/architecture-storage.md § Architecture: database engines (0.3.0) — L1-4 (4 lines)
- docs/architecture-storage.md § Engines and how they store data — L5-24 (20 lines)
- docs/architecture-storage.md § Set-up and creation — L25-39 (15 lines)
- docs/architecture-storage.md § Connections and secrets — L40-50 (11 lines)
- docs/architecture-storage.md § Memory engine — L51-55 (5 lines)
- docs/architecture-storage.md § Key-value layout (Redis, DynamoDB, Cassandra) — L56-63 (8 lines)
- docs/architecture-storage.md § Limits to know — L64-72 (9 lines)
- docs/architecture-storage.md § Deviations as built (0.3.0, ADR-099) — L73-84 (12 lines)
- docs/architecture-storage.md § Decided questions — L85-89 (5 lines)
- docs/architecture-storage.md § Decisions — L90-96 (7 lines)
- docs/architecture-storage.md § Fault details and engine features (1.1.0) — L97-102 (6 lines)
- docs/architecture-storage.md § Verification summary, retention and paging (1.2.0) — L103-106 (4 lines)
- docs/architecture-teams.md § Architecture: teams, ownership and registration (0.4.0) — L1-4 (4 lines)
- docs/architecture-teams.md § Ownership instead of grants — L5-11 (7 lines)
- docs/architecture-teams.md § Registration — L12-22 (11 lines)
- docs/architecture-teams.md § Teams and tokens — L23-29 (7 lines)
- docs/architecture-teams.md § Key-value engines — L30-33 (4 lines)
- docs/architecture-teams.md § Decisions — L34-37 (4 lines)
- docs/architecture-transport.md § Architecture: transport and TLS (0.1.0, launcher 0.2.0, rule of 0.6.1) — L1-4 (4 lines)
- docs/architecture-transport.md § Modes (0.6.1) — L5-21 (17 lines)
- docs/architecture-transport.md § Launcher mode (0.2.0, unchanged in 0.6.1) — L22-32 (11 lines)
- docs/architecture-transport.md § Certificate and key — L33-42 (10 lines)
- docs/architecture-transport.md § TLS settings — L43-51 (9 lines)
- docs/architecture-transport.md § Session cookie and credentials — L52-57 (6 lines)
- docs/architecture-transport.md § Plugin and decorations — L58-63 (6 lines)
- docs/architecture-transport.md § Container — L64-69 (6 lines)
- docs/architecture-transport.md § Start-up order — L70-77 (8 lines)
- docs/architecture-transport.md § Components (Rust, module `transport`) — L78-90 (13 lines)
- docs/architecture-transport.md § Decisions — L91-103 (13 lines)
- docs/architecture-transport.md § Tests (0.6.1) — L104-114 (11 lines)
- docs/architecture-transport.md § Known limitations — L115-122 (8 lines)
- docs/architecture-transport.md § 1.0.1: loopback switch and key files — L123-126 (4 lines)
- docs/architecture-ui.md § Architecture: interface menu, pages and filters (0.4.0) — L1-4 (4 lines)
- docs/architecture-ui.md § Menu — L5-9 (5 lines)
- docs/architecture-ui.md § Pages — L10-23 (14 lines)
- docs/architecture-ui.md § Configuration sections (REQ-078) — L24-33 (10 lines)
- docs/architecture-ui.md § Map (REQ-074, REQ-075, REQ-077) — L34-41 (8 lines)
- docs/architecture-ui.md § API page (REQ-076, REQ-077) — L42-48 (7 lines)
- docs/architecture-ui.md § Account page (REQ-079) — L49-52 (4 lines)
- docs/architecture-ui.md § REST additions (0.4.0) — L53-67 (15 lines)
- docs/architecture-ui.md § Non-functional targets (0.4.0, assumptions, not measured) — L68-73 (6 lines)
- docs/architecture-ui.md § Interface redesign (1.1.0) — L74-99 (26 lines)
- docs/architecture-versions.md § Architecture: API versions and republication (1.0.1) — L1-4 (4 lines)
- docs/architecture-versions.md § API version from the path (REQ-157, REQ-158) — L5-11 (7 lines)
- docs/architecture-versions.md § Republication (REQ-159, REQ-160) — L12-18 (7 lines)
- docs/architecture-versions.md § Tests — L19-26 (8 lines)
- docs/architecture-versions.md § Limits — L27-30 (4 lines)

- docs/architecture-verification.md § Architecture: contract rules and EXPECTED data (2.1.0) — L1-4 (4 lines)
- docs/architecture-verification.md § Warning for a provider with no definition (REQ-207) — L5-10 (6 lines)
- docs/architecture-verification.md § Mandatory and optional data (REQ-208, REQ-209) — L11-17 (7 lines)
- docs/architecture-verification.md § EXPECTED data (REQ-210, ADR-264) — L18-25 (8 lines)
- docs/architecture-verification.md § Standard annotations (REQ-210, REQ-211, ADR-263) — L26-38 (13 lines)
- docs/architecture-verification.md § Components — L39-48 (10 lines)
- docs/architecture-verification.md § Limits — L49-52 (4 lines)
- docs/architecture-navigation.md § Architecture: navigation of teams, APIs and endpoints (2.1.0) — L1-4 (4 lines)
- docs/architecture-navigation.md § Pages and routes — L5-19 (15 lines)
- docs/architecture-navigation.md § Data — L20-25 (6 lines)
- docs/architecture-navigation.md § api_state (ADR-269) — L26-32 (7 lines)
- docs/architecture-navigation.md § Navigation module — L33-36 (4 lines)
- docs/architecture-navigation.md § Non-functional targets (assumptions, to measure) — L37-42 (6 lines)
- docs/architecture-navigation.md § Limits — L43-47 (5 lines)

Refresh with `scripts/doc-index.sh docs/architecture*.md` after any change of a managed doc.

## Status

- 0.0.1 to 0.1.0 released (plans archived; decisions ADR-030 to ADR-063).
- 0.2.0 released: launcher, settings file, aliases, map, faults, MCP, Maven Central (ADR-064 to ADR-085); REQ-048 visibility decided (ADR-085).
- 0.3.0 released: six database engines and the memory store, severity, outage endpoint, history (ADR-086 to ADR-099); deviations in ADR-099 (open debt: start-up sweep of orphan documents; memory engine offered off loopback).
- 0.4.0 released: teams and ownership, registration, removal and reassignment, UI, plain token listener (ADR-100 to ADR-120; ADR-100, ADR-101, ADR-118 superseded at 0.6.1).
- 0.4.1 released: hardening (ADR-121 to ADR-139).
- 0.5.0 released: Camel 4, HttpClient 5 and Retrofit models, localhost HTTP and HTTPS (ADR-140 to ADR-151).
- 0.6.0 released: standalone Camel and XML routes, splash screen, community files, project page (ADR-152 to ADR-168).
- 0.6.1 released: HTTPS for every connection, plain HTTP on `127.0.0.1` only (opt-in), the `certificate` command, one broker-URL rule (ADR-169 to ADR-180); ADR-181 (rustls provider stays `ring`) decided at its consolidation. Superseded at 0.6.1: ADR-026 (plugin part), ADR-051, ADR-060, ADR-100, ADR-101, ADR-112 (warning part), ADR-118, ADR-119 (container part), ADR-173; ADR-059 amended (no start without a pair).
- 1.0.1 to 1.2.2: developed after 0.6.1 (the version moved to 1.0.0 at that release); no separate snapshot of the intermediate versions is in `releases/`. Decisions: 1.0.1 to 1.0.3 ADR-182 to ADR-201 (plan `architecture-plan-1.0.1.md`); 1.1.0 ADR-202 to ADR-220; 1.2.0 ADR-221 to ADR-237; 1.2.1 ADR-238 to ADR-241; 1.2.2 ADR-242 (store module split, no behaviour change). Superseded inside the line: the reuse-or-replace authority rule of ADR-180 (ADR-183) and the `--force` authority rule of the certificate doc (1.0.1).
- 2.0.0: opened after 1.2.2, not released (its entry is in the changelog; no architecture change beyond the 2.0.1 plan).
- 2.1.0 (PLAN): REQ-207 to REQ-223 planned; ADR-261 to ADR-273; no new crate, no new Java dependency; the plugin switch stays `contractbroker.skip` (default `true`); `tls/broker.crt` carries the chain (leaf, then authority).
- 2.0.1 (in development, plan `ai-docs/architecture-plan-2.0.1.md`): Flutter apps (Dart annotation package, command line, Gradle plugin for Android in Part B) and the README splash picture (REQ-204); ADR-243 to ADR-260 (ADR-259 licence and ADR-260 Dart SDK decided at the REFINE). Verdict: the whole list does not fit one development comfortably; Part A is for 2.0.1, Part B moves to 2.0.2 if not green (ADR-257).

## Verification at the 1.2.2 release (architect, step 2.4)

- Rust module graph (`docs/code-architecture.md`): checked against the `use crate::` lines, single and multi-line, of `store` (with `kv/` and `sql_common/`), `health`, `mcp`, `transport`, `web`, `retention`, `verification`, `settings` and the top modules. Matches. Edges in the table but not drawn in the diagram: `health` to `api` and `store`, `mcp` to `store`, `web` to `api`, `store` to `map` is drawn. Reported in Future work (secondary, not an error).
- Store split (ADR-242): `store/sql_common.rs` includes `shared, store, admin, account, map, history, security, retention` from `store/sql_common/` (MySQL and SQLite); `store/kv/store.rs` has child modules `account, admin, contracts, history, interactions`. Matches the text of the code architecture and of `architecture-storage.md`.
- Java module graph (POMs of `java/*/pom.xml`): the five modules of 0.6.1 plus `contract-runner`, `contract-gradle-plugin`, `contract-gradle-marker`, and the unpublished aggregator `contract-coverage`. Runner depends on analysis, client and core; analysis on annotations and core; client on core; marker on gradle plugin. The Maven and Gradle plugin POMs also depend directly on analysis, client, core and annotations: the diagram draws only the runner edge (secondary, reported).
- Versions: `Cargo.toml` 1.2.2 (crate list below). `rust-version = "1.100"` is the installed stable toolchain (rustc 1.100.0, 2026-11-09): the 1.2.0 open check is closed; the MSRV of each new crate is checked by the Principal Engineer at the gate.
- Human docs fixed by the architect: the "planned" wording of the 1.0.1 loopback change (`docs/architecture-transport.md` § 1.0.1, the page doc was already past tense); the retired `undeclaredProvider` option removed from the modes and the external-file rules (`docs/architecture-plugin.md`, 1.2.0 stale wording closed); the overview links to the module architecture; the storage doc gained the 1.2.2 layout.

## Open questions

- Answered by the owner at the 2.1.0 REFINE (was `[SEVERE PRODUCT-CHANGING]`): option (b), every contract plugin is off by default and has its own switch, named `contractbroker.skip` in all of them (Maven property, Gradle `contractBroker { skip }` and `contractBrokerFlutter { skip }`); the release notes name the switch for each plugin (ADR-265, plan section 2 and 8).
- `[TECHNICAL]` 2.1.0: `@ContractExpected` name; standard annotation list fixed (ADR-263); MySQL tag `mysql:26.10` (latest GA, ADR-271; `mysql:9.7` LTS is the fallback); the CI guide's release-branch pattern is a placeholder `release*` (ADR-272); the Dart library gets no EXPECTED flag in 2.1.0 (future work).
- `[TECHNICAL]` 2.1.0: the switch default flips to `true` in the Maven, Gradle and Flutter Gradle plugins (ADR-265): a build that relied on the default publishes and checks nothing after 2.1.0; one release-note item per plugin. The Dart command line has no switch.
- `[TECHNICAL]` 2.1.0: the EXPECTED marker in the client definition is additive; to be confirmed by a test that the broker ignores unknown fields (ADR-264).

## Open questions (earlier)

- Closed at the 2.0.1 REFINE (owner's answers): the licence of `contract_broker_annotations` is BSD-3-Clause, the rest stays GPL-3.0-only (ADR-259); the Dart SDK 3.14.3 may be downloaded into the owner's home folder, the Flutter SDK was not asked for (ADR-260).
- 2.0.1 `[TECHNICAL]`: the Flutter SDK is not installed here and is not installed in 2.0.1 (ADR-253); the owner approved only the Dart SDK in this REFINE (ADR-260).
- Decided by the owner at the 1.0.1 REFINE (final): set-up token in the owner-only local page `setup-open.html`, deleted when the broker stops (ADR-187); Gradle plugin on Maven Central only, no Gradle Plugin Portal (ADR-197); admin exemption, same-key renewal, loopback off by default, Gradle with Groovy and Kotlin, Kotlin from compiled classes, Camel 3 standalone only, camel-ahc, last publish wins with history, API version as a label, reload on the configuration page only.
- To verify on real platforms (not in the repository): Safari keeps a `Secure` cookie over plain `127.0.0.1` (ADR-062, ADR-178); Safari, Chrome and Firefox accept the server certificate signed by the authority, and Safari keeps the launcher's exception (ADR-082, ADR-180); macOS and Windows warnings for unsigned executables (ADR-084); Windows ACL on the Windows runner (ADR-186).
- Closed answers kept for the record: Q1 "100% secure" (ADR-059 to ADR-062, ADR-090); 0.2.0 Q1 (ADR-084), Q2 (ADR-082, ADR-083); 0.3.0 Q1 (ADR-092), Q2 (ADR-091); 0.4.0 Q1 (ADR-103), Q2 (ADR-100, ADR-101 superseded), Q3 (ADR-116, ADR-113); 1.2.0 Q1 (ADR-233), Q2 (ADR-233, amended at the build: any writer and administrators), Q3 (ADR-236), Q4 (ADR-222, ADR-231).

## Decisions summary (details in the ADRs)

- Broker in Rust (axum, tokio, sqlx, rustls, argon2, rmcp); plugins in Java 17 bytecode (ASM, Jackson, JDK HTTP client), static analysis of `.class` bytes, no class loaded (ADR-001 to ADR-016).
- JavaScript only on the login and configuration pages (ADR-045) and the one splash script on every page (ADR-156); read pages stay without JavaScript.
- Transport: HTTPS for every connection, TLS 1.3 only, HTTP/1.1; plain HTTP only on `127.0.0.1`, opt-in, peer rule at accept (ADR-059, ADR-169 to ADR-172, ADR-176); session cookie always `Secure` (ADR-062); PEM files by path, reload on the configuration page only (ADR-061, ADR-184).
- Authority plus server certificate made by `contract_broker certificate`; launcher local certificate ECDSA P-256 (ADR-180, ADR-083, ADR-182 to ADR-183).
- Accounts: roles `untrusted`, `reader`, `writer`, `admin`; Argon2id, 4 hashes at a time (ADR-041 to ADR-058); sessions idle 30 min, absolute 12 h (ADR-043); login limit per address and trusted proxies (ADR-121, ADR-188, ADR-189).
- Team tokens: random 256-bit, SHA-256 stored, one active per team (ADR-005, ADR-036, ADR-052).
- Storage: six SQL and key-value engines plus memory behind one set of store traits; key-value engines use `transact` for each atomic step (ADR-086 to ADR-094, ADR-117, ADR-119); the SQL engines' constraints in the database (ADR-003, ADR-036).
- Owner (team) on each service; removal deletes the team's services; reassignment by administrators (ADR-113 to ADR-116).
- Container: distroless nonroot, `linux/amd64`, certificate and key mounted at run time, port 8443 (ADR-054, ADR-055, ADR-061, ADR-179).
- Publication by digest: an unchanged republication writes nothing (ADR-193); API version by path at read time (ADR-192).
- Gradle and Maven plugins share the `contract-runner` module (ADR-197 to ADR-199); Kotlin metadata from compiled classes (ADR-200).
- Import and paging: browser import by any writer or administrator, Swagger 2.0 converted by the broker with the plugin's rules (ADR-233, ADR-236); lists paged with a total header (ADR-226); retention off by default; the latest run goes too when a rule deletes it (ADR-222, ADR-228 to ADR-231).
- Dependencies: no runtime dependency added without a reason in the quality doc; `serde_yaml_ng` for the import (ADR-237); `aws-lc-rs` not used by the rustls provider (ADR-181, ADR-213).
- 2.0.1 (planned, ADR-243 to ADR-260; detail in `docs/architecture-mobile.md`): Flutter apps through two Dart packages in `dart/` (annotation with no dependency; command line with `analyzer`, static reading of `lib/`, no code run); an app is a broker service with clients only, no schema change (ADR-246); both checks read the existing REST API; the app-side rules are a Dart port checked by fixtures shared with Java (ADR-248); the Gradle plugin is a thin wrapper of the Dart command line (ADR-249); token only in the environment (ADR-250); licence of the annotation package BSD-3-Clause, the rest GPL-3.0-only (ADR-259); the README picture is a 360 px copy floated right (ADR-256).

## NFR targets (assumptions unless measured)

- Measured at 0.6.1 (`docs/architecture-measures.md`, 8 processors, Linux x86_64, PostgreSQL 17 in Docker, release build): service list p95 3.3 ms (1,000 services, 10 versions; target under 200 ms); versions of a service p95 0.6 ms; one document p95 0.3 ms; map p95 18.3 ms (500 services, 5,000 calls; target under 300 ms); plugin analysis 0.8 s (500 classes; target under 60 s). Concurrent writes: Redis 50 writers, 0 failed, 476 retries, p95 77 ms; DynamoDB Local 50 writers, 0 failed, 798 retries, p95 4062 ms.
- 0.0.1 targets: `docs/architecture-quality.md` § Non-functional targets (not measured).
- 0.1.0: sign-in p95 under 300 ms on the reference 2-vCPU server; at most 4 concurrent hashes; one indexed query per session check, `last_seen_at` written at most once a minute; image under 60 MB compressed (assumption); TLS handshake p95 under 20 ms (assumption); handshake timeout 10 s; at most 1024 open connections.
- 0.2.0: launcher browser opened within 3 s without a database; local certificate made or reused within 1 s (assumption); database test 5 s timeout; test+save+connect within 10 s; map read p95 under 300 ms for 500 services and 5,000 calls.
- 0.3.0: outage answer p95 under 300 ms on PostgreSQL (500 services, 5,000 calls), other engines under 1 s (assumption); set-up test within 10 s; history at most 500 entries per request, default 100; start-up re-derivation under 5 s for 500 services (assumption); one active token per team and one administrator under concurrency in every engine (conformance tests).
- 0.4.0: registration under 50 ms; endpoint listing under 300 ms for 10,000 rows (1000-row cap); map of 500 services under 1 s; migration of 10,000 services under 5 s; peer rule per connection; owner check in the write transaction.
- 0.4.1: read p95 under 200 ms (1,000 services, 10 versions), map p95 under 300 ms, plugin analysis under 60 s (500 classes), measured by `scripts/measure.sh`; login check one store round trip; health route under 20 ms with PostgreSQL; paged reads of Cassandra and DynamoDB 500 items per page (assumption).
- 0.5.0: the three models add at most 20% to the 500-class measurement; no new runtime dependency in any shipped artefact; no class loaded, no route or request executed.
- 0.6.0: binary growth at most 1.3 MB (splash picture); project page no script, each picture at most 300 KB, all at most 1.5 MB; broker pages: one extra script and the splash image only when the dialog opens.
- 0.6.1 (not measured): start-up with the default pair under 0.5 s; certificate command under 1 s; HTTPS keep-alive throughput not more than 10 % below the 0.6.0 figure (compare at release with `tests/measure.rs`; not a gate); TLS handshake one ECDSA P-256 signature per new connection (a few milliseconds, to measure); 10 s handshake timeout and 1024-connection limit unchanged.
- 1.1.0 (assumptions): CSP unchanged (`script-src 'self'`, no inline script or style); no request outside the broker origin from any page; reference page 300 operations and 500 schemas under 1 s; added static assets at most 120 KB source; binary growth at most 150 KB over 1.0.1 (measure at release with `scripts/measure.sh`); contrast 4.5:1 in both themes; usable from 320 px width.
- 1.0.1 (assumptions, to measure): certificate make or renew under 1 s; reload under 1 s, existing connections unaffected; sign-in p95 still under 300 ms (one tally call per attempt); API and map targets of 0.4.1 unchanged; republication of an unchanged version writes nothing; Gradle publish and verify under 60 s for 500 classes; Camel YAML and version reads add at most 10 % to the 500-class measurement.
- 1.2.0 (assumptions, detail in `ai-docs/architecture-plan-1.2.0.md`): paged list of 100 rows out of 10,000 p95 under 300 ms (PostgreSQL); service page with 500 runs and 50 consumers under 300 ms; retention batches of 1,000 rows, each under 1 s, a pass over 100,000 runs under 5 min; import file at most 10 MiB, its Swagger 2.0 conversion under 2 s; binary growth at most 500 KB; static assets at most 60 KB source.
- 2.0.1 (assumptions, to measure; `docs/architecture-mobile.md`): static check of an app with 200 Dart files and 100 calls under 30 s, warm cache; one publish under 5 s on the network, 3 retries, 10 s timeout; release build of the example the same size with and without the annotation, no contract text in it; broker binary growth 0 KB (measure with `scripts/measure.sh` at release); the token in no file, log or app build.

## Crates (requirements in `Cargo.toml` at 1.2.2; reasons and licences in `docs/architecture-quality.md`)

- Broker runtime: argon2 0.6.0, askama 0.16.1, aws-config 1.14.0 and aws-sdk-dynamodb 1.143.0 (optional, dynamodb feature), axum 0.8.9, base64 0.23.1, chrono 0.4.45, clap 4.6.10, directories 6, futures-util 0.3, http-body-util 0.1.5, hyper-util 0.1.22, open 5.4, rand 0.10.5, rcgen 0.14.12 (crypto, pem, ring), redis 1.8.4 (optional), rmcp 3.13.0, rpassword 7.5.5, rustls 0.23.48 (ring, std), rustls-native-certs 0.8.5 (cassandra), rustls-pki-types 1.16.0, scylla 1.10.0 (rustls-023, cassandra), serde 1.0.230, serde_json 1.0.157, serde_yaml_ng 0.10.0 (import, ADR-237), sha2 0.11.3, sqlx 0.9.1 (optional, SQL engines), thiserror 2.0.21, time 0.3, tokio 1.54.1, tokio-rustls 0.26.6 (ring), toml 1, tower 0.5, tower-http 0.7.1 (timeout), tracing 0.1.44, tracing-subscriber 0.3.23, url 2.5.9 (optional), uuid 1.29.3 (v7), x509-parser 0.18.1.
- Windows only (`cfg(windows)`): windows-sys 0.101.0 (MIT OR Apache-2.0; Win32_Foundation, Win32_Security, Win32_Security_Authorization, Win32_Storage_FileSystem, Win32_System_Threading; ADR-186).
- Dev: futures-core 0.3.31, png 0.18.1 (ADR-165), rustls (tls12), sqlx (postgres), testcontainers-modules 0.15.0 (blocking, postgres; ADR-004, ADR-037, ADR-098), tokio (io-util), tower 0.5.3.
- Transitive, relevant to TLS: `ring` 0.17.14 (rustls, sqlx, rcgen; ADR-181); `aws-lc-rs` 1.19.0 (through the AWS SDK; the 1.1.0 feature change drops it where the SDK allows, ADR-213).
- Java (versions in the POMs; reasons in `docs/architecture-quality.md`): `kotlinx-metadata-jvm` 0.9.0 (Apache-2.0, analysis runtime, 1.0.1); `dev.gradleplugins:gradle-api` 8.11.1 (compile-only) and `gradle-test-kit` 8.11.1 (test); Camel 3.22.4 (`camel-core`, `camel-http`, `camel-ahc`, `camel-yaml-dsl`, `camel-xml-jaxb`; test); the Kotlin JVM Gradle plugin (test fixture only). No Java library is recorded as added for 1.2.0 to 1.2.2 (not re-checked against the POMs at 1.2.2).
- Toolchain: `rust-version = "1.100"` (equal to the installed stable rustc 1.100.0); Java 17 bytecode.
- 2.0.1 (planned, pub.dev versions of 2026-12-10, pinned at development; licences BSD-3-Clause or MIT): Dart command line `analyzer` 14.7.0, `http` 1.6.0, `args`, `yaml`; dev `test`, `lints`, `coverage` 1.16.2; example `dio` 5.11.1 (MIT), `http` 1.6.0. Java: no new library. CI actions pinned by commit (Dart SDK, Flutter SDK for Part B, osv-scanner). Tools: standalone Dart SDK 3.14.3 approved for `$HOME/dart-sdk/3.14.3/` (ADR-260, installed by the Principal Engineer), Flutter not installed, Android SDK in `~/Android/Sdk` (platform 34, build-tools 34.0.0), ImageMagick `convert` (used for the README copy).

## Risks (for future work)

- 2.0.1 (planned): Flutter size and split (ADR-257; Part B may move to 2.0.2); analyser API changes (pin, fixtures); two comparison implementations (shared fixtures, ADR-248); static reading misses dynamic code (unresolved, documented); pub.dev name `contract_broker_annotations` returned 404 on 2026-12-10 (assumed free, owner checks at first publish); GitHub keeps `align="right"` on the README image (to verify after the push; the picture is removed if not, REQ-204); no Flutter SDK here, Part B verified in CI first; Dart in the quality suite needs the `/change-workflow` run.
- 1.0.1: per-address sign-in lock behind one shared proxy not in the trusted list locks every user of that proxy for 15 minutes (owner's rule; stated on the page). The set-up token page (ADR-187) asks for no token from the user, but a browser that keeps the file URL shows the path in its history. Gradle is on Maven Central only (ADR-197): users add mavenCentral() to pluginManagement. `caCertificate` comma list: a path with a comma is not supported. Kotlin metadata depends on the Kotlin version (fixture on Kotlin 2.x). Camel 3 standalone is tested with fixtures only. Docker Desktop relaxation (ADR-185) is a judgment; the container logs it. Trusted-proxy change needs a restart (REQ-051 rule). Gradle 9 is tested by TestKit, the API jar is 8.11.1.
- 0.6.1 breaking change in a patch version (chosen by the user): plain HTTP from other machines stops; the release notes say so (containers without mounts, `http://` pipelines, example run and README steps need the pair).
- Safari may refuse the `Secure` cookie over `127.0.0.1` plain HTTP (ADR-178); browsers may refuse the authority-signed server certificate (ADR-180). Both need the platform check above.
- The authority key is the trust root: its loss or leak needs a new authority and new client trust (ADR-180). From 1.0.1 a renewal keeps the key, so a leak is not cured by renewal (ADR-183).
- Expiry at 365 days stops the broker at start (ADR-172): renew with `--force` or on the configuration page.
- 0.5.0: Camel 4.19+ needs Spring Boot 4 and JDK 21 for the starter (example kept on Spring Boot 3.5); `localhost` may resolve to `::1` while `serve` listens on `127.0.0.1`; JDK path validation of a non-CA self-signed leaf; Camel and HttpClient 5 response fields not checked for breaking changes (ADR-143, ADR-144).
- 0.4.0: migration owner choice (ADR-104) to announce; plain token calls exposed the token on a network by user decision (ADR-100, superseded at 0.6.1).
- 0.3.0: scope size; Docker needed for the coverage run; Cassandra and DynamoDB limits (partition by service scope, 300 KB chunks, on-demand cost is the owner's); Redis durability is the server's configuration; container image size (AWS SDK).
- 0.2.0: macOS Gatekeeper and Windows SmartScreen for unsigned executables (ADR-084); database password in clear in the settings file (business accepted); `rmcp` build time; Maven Central first real publish only at the first tag and versions immutable.
- Shallow constant propagation: some URLs unresolved (ADR-017). Spring Boot 4 Jackson 3 packages: assumption, verified by the fixture only. Plugin dependency clashes with Maven libraries (shading since 0.4.1, ADR-132).
- Swagger 2.0 conversion may change types or names; only fixture tests check it (ADR-030). Maven versions with `+` are refused (ADR-032). Verify with no fallback (ADR-034).
- 0.1.0: the initial `admin`/`password` account is open to the first visitor until its password changes (accepted by the user, REQ-038); JavaScript page has no automated test beyond the browser run (ADR-135); GHCR package visibility is the owner's setting; HSTS stays in browsers after a switch to plain HTTP; a Java client trusts only what its JDK trusts (ADR-133 gives the CA file).

## Future work (open, from 0.6.1 to 1.2.2)

- Verify on platforms before the next release that uses them: Safari with the plain loopback listener and the launcher (ADR-062, ADR-082, ADR-178); browser acceptance of the authority-signed certificate (ADR-180); macOS and Windows warnings (ADR-084).
- Measure the 0.6.1 figures not measured yet (start-up with the default pair, certificate command, handshake, keep-alive throughput against 0.6.0) in `tests/measure.rs` and `docs/architecture-measures.md`; measure the 1.2.0 figures with retention off and on at release.
- Consider the switch to `aws-lc-rs` as the rustls provider in a dedicated release with handshake tests (ADR-181).
- Key-value backfill of former grants uses the first team name, SQL the lowest id (ADR-119 item 4, ADR-104): align later by team ids.
- Open debt from 0.3.0 (ADR-099): start-up sweep of orphan documents; the memory engine offered in the set-up form only on loopback (the server refuses it off loopback).
- Per-address login and registration limits behind a proxy: CIDR entries and RFC 7239 `Forwarded` are future work (ADR-122, ADR-189).
- Maven Central and the container image size remain to measure at each release (ADR-080, ADR-054).
- 1.0.1 items for later: a Gradle example project (not asked); Gradle Plugin Portal (not chosen, ADR-197); certificate revocation and OCSP (roadmap "later"); REQ-088 and REQ-108 stay outside 1.0.1 (owner). REQ-088, REQ-108, REQ-177 are largely in CI and the Dockerfile already: the Product Manager keeps them planned until their batch tests exist.
- 1.1.0 items for later: owner's wording "dialog" read as the view each menu entry opens (business MINOR decision; modal dialogs later if asked); Swagger look is own rendering (ADR-203), swagger-ui-dist the later option (size and CSP cost in ADR-203); browser specs need a headless Firefox (CI browser job).
- 1.2.0 items for later: key-value engines page the runs of a service by reading them all (no index; acceptable while retention is on); endpoint and client documents, `GET /api/v1/teams` and the API page's endpoint listing are not paged (assumption, REQ-191 read as lists of rows); the retention pass and the import have no lock across engines, several instances rely on idempotent statements (ADR-229); a Swagger 2.0 feature outside the conversion rules is refused in the browser while the plugin converts it (say so in the release notes); YAML parser `serde_yaml_ng` with `cargo deny` and the billion-laughs fixture (fallback `serde_norway`).
- 1.2.2 (verification, for the Principal Engineer): `docs/code-architecture.md` draws no edge for `health` to `api` and `store`, `mcp` to `store`, `web` to `api`, nor the direct POM edges of the Maven and Gradle plugins to analysis, client, core and annotations; the table has them. Add them to the diagram or state that the diagram shows the main edges only.
- 2.0.1 (for the Principal Engineer and the command): the workflow changes listed in the plan section 12 (quality suite with Dart, `scripts/version.sh`, `scripts/feature-coverage.sh`, new `scripts/dart-check.sh` and `scripts/dart-coverage.sh`, CI jobs `dart`, `pub-dev`, `flutter-app`, rules 7, 7b, 10, 11 of `AGENTS.md`, clone-workflow templates) go through `/change-workflow`; the owner's pub.dev publisher and automated publishing; the Part B cut (2.0.2) if the gate is not reached; the project page sentence of REQ-203 is fixed now (ADR-258), the release regenerates the page.
- 1.2.2 (for the Documenter): the changelog does not mention the store module split (ADR-242, no behaviour change); a Changed bullet can say so.

## Component map (verified at 1.2.2; module edges in `docs/code-architecture.md`)

Rust (`src/`, `lib.rs` wires the modules, `main.rs` calls `app::run`): account, admin, api (`api/`: account, certificates, endpoints, history, import, map, paging, setup, teams), app, auth, config, control, definitions, document, error, health, launcher, map, mcp, model, resolve, retention, rights, session, settings (`settings/`: database, tests), splash (`splash/`: changes), store (`store/`: accounts, backend, engine, history, map, mod, provision, retention, security, sqlite, mysql, postgres/, sql_common.rs with `sql_common/`, kv/ with `store.rs` and `store/`, memory, redis, dynamodb, cassandra, security, retention), swagger, throttle, transport (`transport/`: certificate, hosts, issue, key_check, local_cert, proxies, windows_acl), ui, verification, web (`web/`: service). Java (`java/`): contract-annotations, contract-core, contract-broker-client, contract-analysis, contract-runner, contract-maven-plugin, contract-gradle-plugin, contract-gradle-marker; contract-coverage is an unpublished aggregator. Examples in `example/`, outside the reactor. Planned 2.0.1: Dart in `dart/` (`contract_broker_annotations`, `contract_broker_flutter`: `project`, `config`, `scan` (analyser), `definition`, `broker`, `check`, `cli`); Part B: `java/contract-flutter-gradle-plugin` and its marker; `example/flutter-app/`; broker: no new module.

## Main flows

A publication (`api::publish`, the body read after the token check, `definitions::check_openapi` or `check_clients`, `Store::publish`; digest comparison); a read (`resolve`, `map`, `endpoints`); a write in one atomic step (`store` checks the owner, ADR-115); the plugins' publish and verify (`PublishRunner`, `VerifyRunner`, `ProjectAnalyzer`, `ClientAnalyzer`, `BrokerClient`, `ContractValidator`, in `contract-runner`, called by the Maven and Gradle plugins); the browser import (`api::import`, `document::parse`, `swagger::convert`, then `Store::publish`).
