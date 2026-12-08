# Architecture notes (AI, owner: architect)

Version 1.2.1 in development (PLAN, REFINE 1 applied: `ai-docs/architecture-plan-1.2.1.md`, decisions ADR-238 to ADR-241, REFINE 1 answers applied, no open question). 1.2.0 (decisions ADR-221 to ADR-237; Q1 to Q4 answered; built as planned except the deviations recorded in ADR-226, ADR-229 and ADR-235; two decisions amended at the 1.2.0 build (REFINE 2): import rights (ADR-233, any writer and administrators) and failed runs under history_months (ADR-230)). Earlier: 1.1.0 (ADR-202 to ADR-220, plan archived at release), 1.0.1 to 1.0.3 (ADR-182 to ADR-201). Private notes: this file is the index; the decisions are in `ai-docs/architecture-adr.md` (ADR-001 to ADR-241, one line each for superseded ones). Next free ADR: ADR-242.

## Index

### Sub-documents (ai-docs)

- ai-docs/architecture-adr.md — ADR-001 to ADR-241 (context, choice, alternatives, reason; superseded ADRs as one line with the replacement); grep `^- ADR-NNN`.
- ai-docs/architecture-plan-1.2.1.md — the plan of 1.2.1: test-suite speed (ADR-240: measure first, one Rust run ADR-239, every test kept); JDK: Gradle 8.11.1 tests on the default JDK, on JDK 21 via CONTRACTBROKER_TEST_JDK21_HOME only when the default JDK is 24 or later; nothing skipped; CI unchanged (ADR-238, ADR-241); no open question.
- ai-docs/architecture-plan-1.2.0.md — the plan of 1.2.0: batches 1 paging, 2 verification summary and retention, 3 service page, 4 reference buttons, 5 plugin bulk declaration, 6 Swagger 2.0 converter, 7 browser import, 8 documents; components, NFR, security, risks, crates, ordered steps, decisions recorded at REFINE; no open question; Q2 (import rights) and the failed-run retention are superseded by ADR-233 and ADR-230.
- ai-docs/architecture-plan-0.0.1.md to ai-docs/architecture-plan-0.6.1.md — the plans of 0.0.1 to 0.6.1 (ordered steps, tests per REQ, NFR, risks). They are archived at release in the latest `releases/<version> - <name>/docs/ai-docs/` (not indexed per plan; the command moves them after the snapshot).
- ai-docs/architecture-plan-1.0.1.md — the plan of 1.0.1 (archived at its release in the snapshot, to be removed at 1.1.0 release).
- ai-docs/architecture-plan-1.1.0.md — the plan of 1.1.0: batches 1.1 to 1.4 (interface and fault details, UI first), 2 (security checks), 3 (examples), 4 (build, delivery, engine features), 5 (Camel response types), 6 (quality); steps, tests per REQ, NFR, risks, ordered implementation; decided at PLAN: own OpenAPI rendering (ADR-203), one route per configuration area (ADR-204), TLS provider ring kept (ADR-213).

### Human docs (managed; `scripts/doc-index.sh`)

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
- docs/architecture-certificate.md § What the command makes — L5-17 (13 lines)
- docs/architecture-certificate.md § The command — L18-35 (18 lines)
- docs/architecture-certificate.md § Renewal (`--force`) — L36-41 (6 lines)
- docs/architecture-certificate.md § 1.0.1: the configuration page — L42-49 (8 lines)
- docs/architecture-certificate.md § The certificates — L50-58 (9 lines)
- docs/architecture-certificate.md § Use by `serve` — L59-65 (7 lines)
- docs/architecture-certificate.md § Components — L66-73 (8 lines)
- docs/architecture-certificate.md § Decisions — L74-81 (8 lines)
- docs/architecture-certificate.md § Tests — L82-90 (9 lines)
- docs/architecture-certificate.md § Limits — L91-95 (5 lines)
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
- docs/architecture-localhost.md § Decisions (0.6.1) — L35-41 (7 lines)
- docs/architecture-localhost.md § Known limits — L42-49 (8 lines)
- docs/architecture-localhost.md § Security — L50-54 (5 lines)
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
- docs/architecture.md § Architecture — L1-9 (9 lines)
- docs/architecture.md § Component map — L10-32 (23 lines)
- docs/architecture.md § Sub-documents — L33-67 (35 lines)
- docs/architecture.md § Main technical decisions — L68-100 (33 lines)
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
- docs/architecture-plugin.md § 1.0.1: shared runner, trust files, Gradle — L104-108 (5 lines)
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
- docs/architecture-splash.md § Limits — L55-59 (5 lines)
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
- docs/architecture-storage.md § Engines and how they store data — L5-22 (18 lines)
- docs/architecture-storage.md § Set-up and creation — L23-37 (15 lines)
- docs/architecture-storage.md § Connections and secrets — L38-48 (11 lines)
- docs/architecture-storage.md § Memory engine — L49-53 (5 lines)
- docs/architecture-storage.md § Key-value layout (Redis, DynamoDB, Cassandra) — L54-61 (8 lines)
- docs/architecture-storage.md § Limits to know — L62-70 (9 lines)
- docs/architecture-storage.md § Deviations as built (0.3.0, ADR-099) — L71-82 (12 lines)
- docs/architecture-storage.md § Decided questions — L83-87 (5 lines)
- docs/architecture-storage.md § Decisions — L88-94 (7 lines)
- docs/architecture-storage.md § Fault details and engine features (1.1.0) — L95-100 (6 lines)
- docs/architecture-storage.md § Verification summary, retention and paging (1.2.0) — L101-104 (4 lines)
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

Refresh with `scripts/doc-index.sh <files>` after any change of a managed doc (line counts changed only).

## Status

- 0.0.1 to 0.1.0 released (plans archived; decisions ADR-030 to ADR-063).
- 0.2.0 released: launcher, settings file, aliases, map, faults, MCP, Maven Central (ADR-064 to ADR-085). REQ-048 visibility decided (ADR-085).
- 0.3.0 released: six database engines and the memory store, severity, outage endpoint, history (ADR-086 to ADR-099); deviations in ADR-099 (open debt: start-up sweep of orphan documents, memory engine offered off loopback).
- 0.4.0 released: teams and ownership, registration, removal and reassignment, UI, plain token listener (ADR-100 to ADR-120; ADR-100, ADR-101, ADR-118 superseded at 0.6.1).
- 0.4.1 released: hardening (ADR-121 to ADR-139; state in `ai-docs/code.md`, `ai-docs/code-history.md`).
- 0.5.0 released: Camel 4, HttpClient 5 and Retrofit models, localhost HTTP and HTTPS (ADR-140 to ADR-151).
- 0.6.0 released: standalone Camel and XML routes, splash screen, community files, project page (ADR-152 to ADR-168).
- 0.6.1 released: HTTPS for every connection, plain HTTP on `127.0.0.1` only (opt-in), the `certificate` command with an authority and a server pair, one broker-URL rule (ADR-169 to ADR-180); ADR-181 (rustls provider) decided at the consolidation of that release. Superseded at 0.6.1: ADR-060, ADR-100, ADR-101, ADR-112 (warning part), ADR-118, ADR-173, ADR-026 (plugin part), ADR-051, ADR-119 (container part), ADR-059 amended (no start without a pair).
- 1.0.1 to 1.0.3 in the changelog, not released: ADR-182 to ADR-201 in `ai-docs/architecture-adr.md`; plan in `ai-docs/architecture-plan-1.0.1.md` (archived at their release). The 1.1.0 plan builds on their code.
- 1.1.0 in development (PLAN, 1st pass): ADR-202 to ADR-220; plan `ai-docs/architecture-plan-1.1.0.md` with batches 1.1 to 6 (UI first). Open questions: none (owner asleep; decisions recorded as TECHNICAL). Requirements: REQ-078, REQ-167 to REQ-181, REQ-088, REQ-108 (see business docs). Superseded at 1.0.1: the reuse-or-replace authority rule of ADR-180 (ADR-183) and the `--force` authority rule of `docs/architecture-certificate.md`. Requirements touched: REQ-044, 045, 089, 091, 123, 138, 145, 148 (rewritten as planned, wording only for the loopback rule: the code already defaults to off, ADR-190).

- 1.2.0 in development (PLAN, 1st pass): ADR-221 to ADR-237; plan `ai-docs/architecture-plan-1.2.0.md` (batches 1 to 8, REFINE done). Requirements REQ-182 to REQ-193 (business). Human docs: `docs/architecture-service-page.md`, `docs/architecture-retention.md`, `docs/architecture-paging.md`, `docs/architecture-external.md`. Owner's answers at REFINE: Q1 the import is the endpoint definition of the version (ADR-233), Q2 writers of the owning team and administrators (ADR-233; amended at the 1.2.0 build to any writer and administrators, accounts belong to no team), Q3 the broker converts Swagger 2.0 (ADR-236), Q4 the latest run goes too when a rule deletes it (ADR-222, ADR-231). No open question.

## Verification at the 0.6.1 release (architect, step 2.4)

- Java module graph: the Maven `<dependencies>` of `java/*/pom.xml` match `docs/code-architecture.md` (plugin to analysis, client, core, annotations; analysis to core and annotations; client to core; core and annotations independent). Five modules, as listed in the pom.
- Rust module graph: checked by reading the `use crate::` lines (single-line grep plus the multi-line imports of `api`, `app`, `launcher`, `admin`, `web`, `session`, `mcp`, `settings`, `control`). Matches: app, launcher, admin, control, transport, settings (the `app` import is test-only), mcp (api, error, session, store); api and web show the listed edges as far as the import blocks were read (not every line was parsed).
- Mismatches to correct in `docs/code-architecture.md` (Future work): `health` also uses `transport` (`src/health.rs:142`, `transport::crypto_provider`) and `store` uses `transport` (`src/store/kv/redis.rs:84`, `src/store/kv/cassandra.rs:101`): both edges are missing from the diagram. The table says `store` uses `settings` and the top-level `map`; no such import was found in `src/store` (`store::map` is the store's own module). The full multi-line check is the Principal Engineer's.
- Versions: `Cargo.toml` and `Cargo.lock` match the crate notes (rustls 0.23.48, rcgen 0.14.11, redis 1.8.4, sqlx 0.9.1, axum 0.8.9, tokio 1.54.1, rmcp 3.12.1, argon2 0.6.0, scylla 1.10.0, aws-sdk-dynamodb 1.141.0, tokio-rustls 0.26.6, hyper-util 0.1.21, x509-parser 0.18.1). Fixed in `docs/architecture-quality.md` (rustls, rcgen, redis rows). `ring` 0.17.14 and `aws-lc-rs` 1.19.0 are both in the tree (ADR-181).
- Human docs: "planned" markers of 0.6.0/0.6.1 removed (architecture, certificate, page, transport); the overview's pre-0.6.1 plain-HTTP sentence replaced.

## Open questions

- Decided by the owner at the 1.0.1 REFINE (no open question): set-up token in the owner-only local page `setup-open.html` of the settings folder, deleted when the broker stops, which redirects to the broker with the token in the fragment (option B, ADR-187); Gradle plugin distributed through Maven Central only, no Gradle Plugin Portal (option A, ADR-197).
- No SEVERE question is open at 1.0.1: the owner's decisions are final (admin exemption, same-key renewal, loopback off by default, Gradle with Groovy and Kotlin, Kotlin from compiled classes, Camel 3 standalone only, camel-ahc, last publish wins with history, API version as a label, set-up token page, reload on the configuration page only, Gradle on Maven Central only).
- To verify on real platforms (not in the repository): Safari keeps a `Secure` cookie over plain `127.0.0.1` (ADR-062, ADR-178); Safari, Chrome and Firefox accept the server certificate signed by the authority, and Safari keeps the launcher's exception (ADR-082, ADR-180); macOS and Windows warnings for unsigned executables (ADR-084); Windows ACL on the Windows runner (ADR-186).
- Closed answers kept for the record: Q1 "100% secure" (ADR-059 to ADR-062, ADR-090); 0.2.0 Q1 (ADR-084), Q2 (ADR-082, ADR-083); 0.3.0 Q1 (ADR-092), Q2 (ADR-091); 0.4.0 Q1 (ADR-103), Q2 (ADR-100, ADR-101 superseded), Q3 (ADR-116, ADR-113: the history stays under the name, shown to everyone as recorded).

## Technical decisions (TECHNICAL, decided here; details in ADRs)

- JavaScript only on the login and configuration pages (ADR-045) and the one splash script on every page (ADR-156); read pages stay without JavaScript. The business text "the page calls the broker's REST API" is consistent with this.
- Transport at 0.6.1: HTTPS for every connection (main listener on any address, TLS 1.3 only, no start without a pair); plain HTTP only on `127.0.0.1` as an opt-in listener that closes other peers at accept (ADR-169 to ADR-171, ADR-176); session cookie always `Secure` (ADR-062); PEM files by path, restart to renew (ADR-061, ADR-125 for the later reload design).
- Authority plus server certificate made by `contract_broker certificate`; the server pair is loaded by `serve`; clients trust `ca.crt` (ADR-180; validity ADR-174; expired pair stops the start, ADR-172).
- 1.0.1 (ADR-182 to ADR-201): certificate form and renewal with the authority's key (ADR-182, ADR-183); reload on the configuration page (ADR-184); key-file rules by platform (ADR-185, ADR-186); set-up token (ADR-187); sign-in limits and trusted proxies (ADR-188, ADR-189); loopback default-off tests (ADR-190); `caCertificate` list (ADR-191); API version by path at read time, no column (ADR-192); republication by digest (ADR-193); Camel YAML tree reader, Camel version detection, camel-ahc (ADR-194 to ADR-196); Gradle plugin built by Maven with a shared runner and a token outside the configuration cache (ADR-197 to ADR-199); Kotlin metadata (ADR-200); outage over MCP through one operation (ADR-201).
- Admin API under `/api/v1/admin` with the session cookie (ADR-046); command line kept (ADR-053).
- Forced password change gate; administrator reset sets a temporary password (ADR-049, ADR-050).
- Refinements of 0.1.0 (ADR-044, ADR-059, ADR-063): derived CSRF token; JSON content type and Origin on sign-in and registration; TLS 1.3 by configuration with TLS 1.2 code compiled in through sqlx; HTTP/1.1 only with a 30 s header timeout; disabled accounts lose sessions at once; new password differs from the current one; names start with a letter or digit.
- Team removal deletes the team's services (ADR-113); token replacement atomic (ADR-052); owner check inside the write's atomic step (ADR-115, ADR-117).
- Session lifetimes: idle 30 min, absolute 12 h (ADR-043).
- Login rate limit: shared limit of ADR-121 (`src/throttle.rs`, `store::security`); 1.0.1 adds the per-address sign-in key (ADR-188).
- Container: distroless nonroot runtime, `linux/amd64`, HTTPS only with a mounted certificate and key, port 8443, GHCR tags version and latest (ADR-054, ADR-055, ADR-061, ADR-179).
- Dependencies: `argon2` (ADR-042), `tokio-rustls`, `rustls` with `ring` (ADR-181), `rustls-pki-types`, `hyper-util` (ADR-059), `rcgen` (ADR-083, ADR-173 superseded), `x509-parser` (ADR-126); no cookie crate, no `subtle` (ADR-044); `windows-sys` on Windows only from 1.0.1 (ADR-186).
- 0.3.0: six SQL and key-value engines plus memory, one set of store traits (ADR-086 to ADR-092); settings per engine, 0.2.0 files read as PostgreSQL (ADR-093); visibility by one conditional pointer write (ADR-094), one `transact` on every key-value engine from 0.4.0 (ADR-117).
- 0.5.0 and 0.6.0: no runtime dependency added; models and the hardened JDK DOM reader reuse the existing records (ADR-141, ADR-160); the splash is one dialog partial with one script; the project page is static HTML (ADR-152 to ADR-168).
- 0.6.1 plugin: one broker-URL rule in `contract-broker-client` for the plugin and the decorations (ADR-175); no new crate.
- ADR-181 (0.6.1): the rustls provider stays `ring`; the `aws-lc-rs` switch is a future decision with handshake tests (JDK 17 plugin, browsers).
- Rust MSRV 1.100 and Java 17 bytecode unchanged across 0.6.x and 1.0.1.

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
- 1.1.0 (assumptions, detail in `ai-docs/architecture-plan-1.1.0.md`): CSP unchanged (`script-src 'self'`, no inline script or style); no request outside the broker origin from any page; reference page 300 operations and 500 schemas under 1 s; added static assets at most 120 KB source; binary growth at most 150 KB over 1.0.1 (measure at release with `scripts/measure.sh`); contrast 4.5:1 in both themes; usable from 320 px width.
- 1.0.1 (assumptions, to measure): certificate make or renew under 1 s; reload under 1 s, existing connections unaffected; sign-in p95 still under 300 ms (one tally call per attempt); API and map targets of 0.4.1 unchanged; republication of an unchanged version writes nothing; Gradle publish and verify under 60 s for 500 classes; Camel YAML and version reads add at most 10 % to the 500-class measurement.

- 1.2.0 (assumptions, detail in `ai-docs/architecture-plan-1.2.0.md`): paged list of 100 rows out of 10,000 p95 under 300 ms (PostgreSQL); service page with 500 runs and 50 consumers under 300 ms; retention batches of 1,000 rows, each under 1 s, a pass over 100,000 runs under 5 min; import file at most 10 MiB, its Swagger 2.0 conversion under 2 s; binary growth at most 500 KB; static assets at most 60 KB source.

## Crates (requirements in `Cargo.toml` at 0.6.1; reasons and licences in `docs/architecture-quality.md`)

- Broker runtime: argon2 0.6.0, askama 0.16.1, aws-config 1.13.4, aws-sdk-dynamodb 1.141.0, axum 0.8.9, base64 0.23.1, chrono 0.4.45, clap 4.6.10, directories 6, futures-util 0.3, http-body-util 0.1.5, hyper-util 0.1.21, open 5.4, rand 0.10.4, rcgen 0.14.11 (crypto, pem, ring), redis 1.8.4, rmcp 3.12.1, rpassword 7.5.5, rustls 0.23.48 (ring, std), rustls-native-certs 0.8.5, rustls-pki-types 1.16.0, scylla 1.10.0 (rustls-023), serde 1.0.229, serde_json 1.0.156, sha2 0.11.3, sqlx 0.9.1 (mysql, postgres, sqlite, tls-rustls-ring-native-roots), thiserror 2.0.21, time 0.3, tokio 1.54.1, tokio-rustls 0.26.6 (ring), toml 1, tower 0.5, tower-http 0.7.1, tracing 0.1.44, tracing-subscriber 0.3.23, url 2.5.9, uuid 1.29.3 (v7), x509-parser 0.18.1.
- Transitive, relevant to TLS: `ring` 0.17.14 (rustls, sqlx, rcgen); `aws-lc-rs` 1.19.0 (through `aws-smithy-http-client` and rustls, ADR-181).
- Dev: `png` 0.18.1 (ADR-165), testcontainers and rcgen for tests (ADR-037, ADR-098).
- 1.0.1 added: `windows-sys` 0.101.0 (MIT OR Apache-2.0; `cfg(windows)` only; features Win32_Foundation, Win32_Security, Win32_Security_Authorization, Win32_System_Threading; MSRV 1.85).
- 1.2.0: `serde_yaml_ng` 0.10.0 (MIT, MSRV 1.64, broker runtime, ADR-237; fallback `serde_norway` 0.9.42); no Swagger crate (own converter, ADR-236).
- Java: 0.6.1 no new runtime library. 1.0.1 adds: `kotlinx-metadata-jvm` 0.9.0 (Apache-2.0, `contract-analysis` runtime); `dev.gradleplugins:gradle-api` 8.11.1 (Apache-2.0, compile-only); `dev.gradleplugins:gradle-test-kit` 8.11.1 (test); Camel 3.22.4 (`camel-core`, `camel-http`, `camel-ahc`, `camel-yaml-dsl`, `camel-xml-jaxb`, test); the Kotlin JVM Gradle plugin (test fixture only, Apache-2.0). Versions in `docs/architecture-quality.md` at build.
- Rust toolchain: `rust-version = "1.100"` in `Cargo.toml`.
- 1.1.0 changes: no new runtime crate; `aws-config` and `aws-sdk-dynamodb` features changed to drop `aws-lc-rs` (REQ-179, ADR-213); `deny.toml` `yanked = "deny"` (ADR-216); Java: unpublished module `java/contract-coverage` (JaCoCo `report-aggregate`, existing plugin version); Python 3 standard library for `scripts/page-data.py` (ADR-219).

## Risks (for future work)

- 1.0.1: per-address sign-in lock behind one shared proxy not in the trusted list locks every user of that proxy for 15 minutes (owner's rule; stated on the page). The set-up token page (ADR-187) asks for no token from the user, but a browser that keeps the file URL shows the path in its history. Gradle is on Maven Central only (ADR-197): the users of the plugin add mavenCentral() to pluginManagement. `caCertificate` comma list: a path with a comma is not supported. Kotlin metadata depends on the Kotlin version (fixture on Kotlin 2.x). Camel 3 standalone is tested with fixtures only; Camel 3 end of life is the owner's call. Docker Desktop relaxation (ADR-185) is a judgment; the container logs it. Trusted-proxy change needs a restart (REQ-051 rule). Gradle 9 is tested by TestKit, the API jar is 8.11.1.
- 0.6.1 breaking change in a patch version (chosen by the user): plain HTTP from other machines stops; the release notes say so (containers without mounts, `http://` pipelines, example run and README steps need the pair).
- Safari may refuse the `Secure` cookie over `127.0.0.1` plain HTTP (ADR-178); browsers may refuse the authority-signed server certificate (ADR-180). Both need the platform check above.
- The authority key is the trust root: its loss or leak needs a new authority and new client trust (ADR-180). From 1.0.1 a renewal keeps the key, so a leak is not cured by renewal (ADR-183).
- Expiry at 365 days stops the broker at start (ADR-172): renew with `--force` (1.0.1: or the configuration page).
- 0.5.0: Camel 4.19+ needs Spring Boot 4 and JDK 21 for the starter (example kept on Spring Boot 3.5); `localhost` may resolve to `::1` while `serve` listens on `127.0.0.1`; JDK path validation of a non-CA self-signed leaf; Camel and HttpClient 5 response fields not checked for breaking changes (ADR-143, ADR-144).
- 0.4.0: migration owner choice (ADR-104) to announce; plain token calls expose the token on a network by user decision (ADR-100, superseded for 0.6.1).
- 0.3.0: scope size; Docker needed for the coverage run; Cassandra and DynamoDB limits (partition by service scope, 300 KB chunks, on-demand cost is the owner's); Redis durability is the server's configuration; container image size (AWS SDK).
- 0.2.0: macOS Gatekeeper and Windows SmartScreen for unsigned executables (ADR-084); database password in clear in the settings file (business accepted); `rmcp` build time; Maven Central first real publish only at the first tag and versions immutable.
- Shallow constant propagation: some URLs unresolved (ADR-017). Spring Boot 4 Jackson 3 packages: assumption, verified by the fixture only. Plugin dependency clashes with Maven libraries (shading since 0.4.1, ADR-132).
- Swagger 2.0 conversion may change types or names; only fixture tests check it (ADR-030). Maven versions with `+` are refused (ADR-032). Verify with no fallback (ADR-034).
- 0.1.0: the initial `admin`/`password` account is open to the first visitor until its password changes (accepted by the user, REQ-038); JavaScript page has no automated test beyond the browser run (ADR-135); GHCR package visibility is the owner's setting; HSTS stays in browsers after a switch to plain HTTP; a Java client trusts only what its JDK trusts (ADR-133 gives the CA file).

## Future work (from the 0.6.1 release consolidation, still open at 1.0.1 PLAN)

- Correct `docs/code-architecture.md` (Principal Engineer): add `health` → `transport` and `store` → `transport` to the module graph and the table; check `store` → `settings` and `store` → `map` (no import found in `src/store`); check the multi-line `use crate::{...}` imports.
- Verify on platforms before the next release that uses them: Safari with the plain loopback listener and the launcher (ADR-062, ADR-082, ADR-178); browser acceptance of the authority-signed certificate (ADR-180); macOS and Windows warnings (ADR-084).
- Measure the 0.6.1 figures not measured yet (start-up with the default pair, certificate command, handshake, keep-alive throughput against 0.6.0) in `tests/measure.rs` and `docs/architecture-measures.md`.
- Consider the switch to `aws-lc-rs` as the rustls provider in a dedicated release with handshake tests (ADR-181).
- Key-value backfill of former grants uses the first team name, SQL the lowest id (ADR-119 item 4, ADR-104): align later by team ids.
- Open debt from 0.3.0 (ADR-099): start-up sweep of orphan documents; the memory engine offered in the set-up form only on loopback (the server refuses it off loopback).
- Per-address login and registration limits behind a proxy need a trusted-proxy setting (ADR-122): 1.0.1 adds it (ADR-189); CIDR entries and RFC 7239 `Forwarded` are future work.
- Maven Central and the container image size remain to measure at each release (ADR-080, ADR-054).
- 1.0.1 plan items for later: a Gradle example project (not asked); Gradle Plugin Portal (not chosen, ADR-197); certificate revocation and OCSP (roadmap "later"); REQ-088 and REQ-108 stay outside 1.0.1 (owner).

## Future work (1.2.0 PLAN, to carry to the Documenter and the next plans)

- Key-value engines page the runs of a service by reading them all (no index): acceptable while retention is on; measure with retention off at release.
- Endpoint and client documents, `GET /api/v1/teams` and the API page's endpoint listing are not paged (assumption, REQ-191 read as lists of rows); the owner may ask for more.
- The retention pass and the import have no lock across engines; several instances rely on idempotent statements (ADR-229).
- Plugin: the undeclared-provider mode (REQ-024) is retired in 1.2.0; its documents (`docs/architecture-plugin.md`, `docs/business-verification.md`) must say so when built.
- YAML crate `serde_yaml_ng` (batch 7): `cargo deny` and the billion-laughs fixture before the merge; fallback `serde_norway`.
- Converter equality is proven on the shared fixtures only: a Swagger 2.0 feature outside the rules is refused in the browser while the plugin converts it; say so in the release notes.
- `Cargo.toml` `rust-version = "1.100"` is not a Rust release number as far as the architect knows: the Principal Engineer checks it at the 1.2.0 gate; the MSRV of the new crates and of the converter must fit it.
- Retention (Q4): the badge is grey `No test results` when no consumer has a run left (REQ-182, ADR-223); the Product Manager's REQ-189 wording must say the latest run goes too.
- Stale wording found at PLAN: `docs/architecture-plugin.md` § Verification goal and § External API files describe the 0.x undeclared-provider failure; they are rewritten at batch 5 (no change made at PLAN).

## Component map (see docs/code-architecture.md for the verified graph)

Rust: `src/` modules account, admin, api (`api/`: account, endpoints, history, map, setup, teams; 1.0.1 adds certificates and outage), app, auth, config, control, definitions (1.0.1: `api_version`), error, health, launcher, map, mcp (1.0.1: `declare_outage`), model, resolve, rights, session, settings (`settings/`; 1.0.1: `trusted_proxies`), splash (`splash/`), store (`store/`: backend, engine, postgres, mysql, sqlite, sql_common, provision, accounts, history, map, security, kv with memory, redis, dynamodb, cassandra), throttle, transport (`transport/`: certificate, hosts, issue, local_cert; 1.0.1 adds key_check and windows_acl), ui, web; `lib.rs` and `main.rs` only wire them. Java: contract-annotations, contract-core, contract-broker-client, contract-analysis, contract-maven-plugin (plus the examples in `example/`, outside the reactor); 1.0.1 adds contract-runner, contract-gradle-plugin, contract-gradle-marker. 1.2.0 adds the Rust modules `paging`, `verification`, `retention`, `swagger` (pure converter), `document` (JSON or YAML with limits) and `api/import`; no Java module.

## Future work (1.1.0 PLAN, to carry to the Documenter and the next plans)

- Owner's wording "dialog": the plan reads it as the view each menu entry opens (business MINOR decision); modal dialogs are a later option if the owner asks at the morning review.
- Swagger look: own rendering (ADR-203); swagger-ui-dist is the later option (size and CSP cost in ADR-203).
- REQ-179 (one TLS provider) may not be reachable with the SDK's feature set: fallback in ADR-213 (roadmap item, reported).
- REQ-088, REQ-108, REQ-177 are largely in CI and the Dockerfile already (business still says planned): the Product Manager keeps them planned until the batch tests exist.
- Browser specs need a headless Firefox: they run in the CI browser job; locally only when the machine has it.
- Batch rule: the plan asks for a compiling and tested state after each batch; AGENTS rule 7 runs the suite once after the last batch; the Principal Engineer decides the placement of the single run.

Main flows: a publication (`api::publish`, the body read after the token check, `definitions::check_openapi` or `check_clients`, `Store::publish`; 1.0.1: digest comparison); a read (`resolve`, `map`, `endpoints`); a write in one atomic step (`store` checks the owner, ADR-115); the plugin's publish and verify (`PublishRunner`, `VerifyRunner`, `ProjectAnalyzer`, `ClientAnalyzer`, `BrokerClient`, `ContractValidator`; 1.0.1: moved to `contract-runner`, called by the Maven and Gradle plugins).
