# Business notes (AI)

## Index of human docs (managed)

- docs/business.md § Business — L1-14 (14 lines)
- docs/business.md § Purpose and problems solved — L15-20 (6 lines)
- docs/business.md § Parts — L21-25 (5 lines)
- docs/business.md § Users — L26-36 (11 lines)
- docs/business.md § Scope of 0.0.1 — L37-45 (9 lines)
- docs/business.md § Scope of 0.1.0 — L46-53 (8 lines)
- docs/business.md § Scope of 0.2.0 — L54-62 (9 lines)
- docs/business.md § Key decisions — L63-77 (15 lines)
- docs/business.md § Out of scope (0.0.1) — L78-85 (8 lines)
- docs/business.md § Out of scope (0.2.0) — L86-93 (8 lines)
- docs/business.md § Known limitations (expected) — L94-102 (9 lines)
- docs/business.md § Quality requirements — L103-105 (3 lines)
- docs/business-broker.md § Business: broker — L1-4 (4 lines)
- docs/business-broker.md § What it keeps — L5-12 (8 lines)
- docs/business-broker.md § Who uses it — L13-18 (6 lines)
- docs/business-broker.md § Requirements — L19-37 (19 lines)
- docs/business-broker.md § Security — L38-45 (8 lines)
- docs/business-broker.md § Known limitations (expected) — L46-52 (7 lines)
- docs/business-plugin.md § Business: Maven plugin — L1-4 (4 lines)
- docs/business-plugin.md § Scope of analysis — L5-9 (5 lines)
- docs/business-plugin.md § Requirements — L10-21 (12 lines)
- docs/business-plugin.md § Decisions — L22-26 (5 lines)
- docs/business-plugin.md § Out of scope for the plugin in 0.0.1 — L27-30 (4 lines)
- docs/business-verification.md § Business: verification — L1-4 (4 lines)
- docs/business-verification.md § Requirements — L5-18 (14 lines)
- docs/business-verification.md § Principles — L19-23 (5 lines)
- docs/business-verification.md § Known limitations (expected) — L24-27 (4 lines)
- docs/business-access.md § Business: accounts and roles — L1-4 (4 lines)
- docs/business-access.md § Users and roles — L5-13 (9 lines)
- docs/business-access.md § Requirements — L14-22 (9 lines)
- docs/business-access.md § Decisions — L23-29 (7 lines)
- docs/business-access.md § Known limitations (expected) — L30-36 (7 lines)
- docs/business-ui.md § Business: configuration page — L1-4 (4 lines)
- docs/business-ui.md § What it configures — L5-14 (10 lines)
- docs/business-ui.md § Requirements — L15-19 (5 lines)
- docs/business-ui.md § Decisions — L20-25 (6 lines)
- docs/business-ui.md § Out of scope for 0.1.0 — L26-30 (5 lines)
- docs/business-ui.md § Known limitations (expected) — L31-33 (3 lines)
- docs/business-start.md § Business: start and administration — L1-4 (4 lines)
- docs/business-start.md § Requirements — L5-14 (10 lines)
- docs/business-start.md § Decisions — L15-23 (9 lines)
- docs/business-start.md § Known limitations — L25-30 (6 lines)
- docs/business-map.md § Business: interaction map and faulty services — L1-4 (4 lines)
- docs/business-map.md § Service aliases — L5-11 (7 lines)
- docs/business-map.md § Interaction map — L12-15 (4 lines)
- docs/business-map.md § Faulty services — L16-22 (7 lines)
- docs/business-map.md § Decisions — L23-30 (8 lines)
- docs/business-map.md § Known limitations — L31-35 (5 lines)
- docs/business-distribution.md § Business: example and Maven Central — L1-4 (4 lines)
- docs/business-distribution.md § Example — L5-8 (4 lines)
- docs/business-distribution.md § Maven Central — L9-12 (4 lines)
- docs/business-distribution.md § Decisions — L13-18 (6 lines)
- docs/business-distribution.md § Known limitations — L19-22 (4 lines)

## Requirement map

- REQ-001..006, REQ-008..009, REQ-031 broker, 0.0.1 (implemented). File: docs/business-broker.md.
- REQ-007, REQ-030 broker, rewritten at 0.1.0 (implemented 0.1.0). File: docs/business-broker.md.
- REQ-010..014, REQ-016..017, REQ-032 plugin, 0.0.1 (implemented). File: docs/business-plugin.md.
- REQ-015 plugin configuration, 0.0.1 implemented; restated at 0.1.0 with the opt-in (implemented). File: docs/business-plugin.md.
- REQ-018..028 verification, 0.0.1 (implemented). File: docs/business-verification.md.
- REQ-029 Java quality gates, 0.0.1 (implemented). File: docs/business.md.
- REQ-033..038 accounts and roles (implemented 0.1.0). File: docs/business-access.md.
- REQ-039..040 configuration page (implemented 0.1.0). File: docs/business-ui.md. REQ-039 read-only start-up part superseded by REQ-051 (implemented 0.2.0).
- REQ-041..042 container image and its publication (implemented 0.1.0). File: docs/business-broker.md. REQ-042 push proven only at the first v* tag.
- REQ-043..045 HTTPS, no credential in clear (implemented 0.1.0). File: docs/business-broker.md.
- REQ-046..052 start and administration, 0.2.0 (implemented 0.2.0). File: docs/business-start.md. REQ-046 double click, 047 database set-up, 048 database shown (signed-in users see details; anonymous visitors see only connected yes/no), 049 no-database mode, 050 command-line parity, 051 every setting in the interface (supersedes REQ-039 read-only part), 052 local settings file.
- REQ-053..059 aliases, interaction map, faulty services, API, MCP, 0.2.0 (implemented 0.2.0). File: docs/business-map.md. REQ-053 alias annotation, 054 provider accepts alias, 055 map, 056 faulty marking, 057 notifications, 058 REST API, 059 MCP.
- REQ-060..061 Maven Central at release, example folder, 0.2.0 (implemented 0.2.0; REQ-060 never run, proven at the first v* tag; REQ-061 README link pending the Documenter). File: docs/business-distribution.md.
- Next free ID: REQ-062.

## Decisions (0.2.0, PLAN, with reasons)

- User request for 0.2.0 taken as one version (all items). Risk: large; suggested batches for the roadmap at release (see below).
- The double-click interface is the existing web page of the broker (REQ-039, REQ-040) opened in the browser, plus set-up screens. Reason: one interface, no new GUI toolkit. Q1 answered by the user: "Browser (Recommended)"; no native window (SEVERE, resolved in REFINE 0.2.0).
- No database is a state: the broker stays up, warns, and refuses API and MCP calls with an error (REQ-049). Reason: user request; the operator fixes the settings from the interface.
- Settings become editable in the interface and saved to a local settings file: database settings take effect at once after the connection test; other start-up settings at the next start (REQ-051, REQ-052, aligned in REFINE 0.2.0 with ADR-068 and ADR-072). Reason: double click has no environment variables; supersedes REQ-039 read-only part (MINOR, user asked "customise everything").
- Environment variables still override the settings file (MINOR, keeps container and CI behaviour, REQ-041).
- REFINE 0.2.0 (user decision, database visibility): REQ-048 rewritten. Anonymous visitors (not signed in) see on every page (banner) and on GET /api/v1/status only whether a database is connected; signed-in users see host, port, database name and user (never the password). Reason: the user does not want the public to see the database location. Marker of REQ-048 kept (implemented, per user). Consequence for code: the implementation (REQ-048, ui and status route) must hide details from anonymous visitors; the existing test annotated REQ-048 must check it. Architecture doc docs/architecture-start.md § Database set-up still says "every page shows host, port, database name and user" and must be aligned by the architect.
- Database password stored in the local settings file, protected by file permissions only (MINOR, risk recorded in docs/business-start.md and docs/business.md).
- `@ContractServiceName` on the Spring Boot application class; alias unique in the broker; a second claimant is refused at publish (MINOR, REQ-053). Reason: alias must identify one service.
- `@ContractProvider` accepts name or alias; unknown names still fail the build (MINOR, REQ-054, REQ-018).
- Map = latest published client definitions of each service, lines between caller and callee (MINOR, REQ-055).
- Faulty is a signal only: no build failure, no verification change, no deployment block (MINOR, REQ-057 and out of scope).
- Red = direct callers of the faulty service; yellow = direct dependencies (the services it calls). Reading of "those receiving requests to the faulty component" as the faulty service's dependencies (MINOR, REQ-057). Only direct neighbours (MINOR).
- Faulty state set on the page by writer or admin (REQ-040); by API and MCP with a team token covering the service (REQ-031) (MINOR, REQ-056, REQ-058).
- MCP endpoint with the same operations and token rules as the REST API (user request; REQ-059). Public wording: "assistants and tools that speak MCP"; no AI word in human docs or README (rule 5).
- Maven Central: publication only from `v*` tags, signed (user request, REQ-060). Answer to the user (feasibility, not a question): possible through the Sonatype Central Portal. Needs a verified namespace for `name.andrealorenzani` (DNS TXT record on `andrealorenzani.name`), a GPG key, and portal credentials in repository secrets, all set by the owner. Assumption to confirm.
- Example in `example/` (producer with `@ContractServiceName`, consumer with `@ContractProvider` alias), linked from README (REQ-061).

- REFINE 0.2.0 (second pass, user answers, aligned with ADR-068, ADR-082 to ADR-084):
  - macOS and Windows double click = plain executable; Terminal or console window opens, closing it stops the broker; no signed app or installer for now (REQ-046). Reason: user answer, no extra cost (ADR-084).
  - The double-click launcher serves HTTPS on loopback with a locally generated certificate; browser warning accepted by the operator. Scoped exception to the no-self-signed rule (REQ-044, REQ-045, REQ-046). Reason: Safari and session cookie (user answer, ADR-082, ADR-083).
  - REQ-051: database settings take effect at once; other start-up settings at the next start.

## Open questions

- none open. Q1 (resolved): browser page (user answer "Browser (Recommended)"). the two launcher questions of the architect's plan (Q1 plain executable, Q2 local HTTPS) answered by the user in REFINE 0.2.0 (see above).

## Risks

- Scope: seven features plus packaging in one version; high delivery risk (suggest batches at release).
- Double click opens a Terminal (macOS) or console (Windows) window, accepted by the user (plain executable, no signed app in 0.2.0). macOS may ask to allow the unsigned executable (not verified on a Mac).
- Launcher local certificate: browser warning on every browser until accepted; Safari to verify on a Mac before release (ADR-082, ADR-083).
- Database password on disk (REQ-052).
- Faulty marks can stay set (no automatic clear); a team token that covers a service can mark it faulty for everyone reading the map.
- Maven Central publication depends on owner prerequisites; not verifiable from this repository.
- Earlier risks (0.1.0) stay: initial admin public until changed; no login rate limit; untrusted accounts read the REST API (accepted).

## Rejected ideas (0.2.0)

- Native window or GUI toolkit (Q1 answered: browser); e-mail or push notifications (out of scope); automatic failure detection (out of scope); faulty state that blocks builds (out of scope, signal only); transitive impact chains (only direct neighbours).

## Earlier decisions (0.1.0, kept)

- Four fixed roles (untrusted, reader, writer, admin); custom roles future work (user answer Q1).
- Only the web page needs a sign-in; REST reads stay open (user answer Q2). Accepted risk: untrusted accounts read the REST API.
- One write token per team (user answer Q3); shown once; created and revoked on the configuration page.
- HTTPS when a certificate and key are given (REQ-043); plain HTTP on loopback only otherwise (REQ-044); no self-signed generation.
- Plugin option `contractbroker.allowInsecureHttp` kept (REQ-015, REQ-045).
- Initial administrator `admin` / `password` with forced change at first sign-in (REQ-038); logged without the password.
- Temporary passwords by administrator reset only; passwords at least 12 characters, salted slow hash (REQ-034, MINOR).
- Registration open to anyone who reaches the broker; new account is untrusted (REQ-033).
- Writers manage teams, tokens and grants; admin manages users and roles (REQ-036, MINOR).
- Disable, not delete, accounts; last enabled admin cannot be demoted or disabled (REQ-035, REQ-037).
- Container image: environment-only settings, GHCR, tags = version, `latest` for newest release (REQ-041, REQ-042).
- Feature coverage of REQ-041/042 by Rust tests that read the Dockerfile and workflow (MINOR).
- README: What the project is, Installation, Usage, Documentation, License; poem at the end of License (rule 5).

## Future work (for the roadmap)

- Custom roles, audit log of configuration changes, single sign-on, e-mail confirmation, two-factor sign-in, password policy beyond length, login rate limit, login for REST reads.
- Automatic certificate issuance, certificate reload, custom CA option for the plugin.
- Docker Hub or other registries, multi-architecture images.
- Gradle, Spring Boot 2.x, other HTTP libraries, gRPC/GraphQL, runtime verification.
- 0.2.0 follow-ups: automatic failure detection, e-mail or push notifications, faulty state that affects verification (each out of scope for 0.2.0).

## Status

- 0.0.1: all requirements implemented (REQ-001 to REQ-032).
- 0.1.0: REQ-007, REQ-030, REQ-033 to REQ-045, REQ-015 implemented.
- 0.2.0: STATUS done. REQ-046 to REQ-061 implemented (human docs marked; verified by grep). REQ-060 coded, pipeline never run (risk, limitation added to docs/business-distribution.md). REQ-061 README link pending the Documenter.
- 0.2.0 (earlier note): PLAN done. Human docs changed: docs/business.md (index, users, scope, out of scope, limitations), docs/business-start.md, docs/business-map.md, docs/business-distribution.md (new), docs/business-ui.md (REQ-039 decision note). Q1 answered in REFINE (browser); no open questions. REFINE 0.2.0 second pass: REQ-044, REQ-045, REQ-046, REQ-051 and the Security/limitations paragraphs aligned with the launcher decisions (docs/business-broker.md, docs/business-start.md, docs/business-access.md, docs/business.md). Index refreshed by hand (no shell available); the command should run scripts/doc-index.sh to confirm.
