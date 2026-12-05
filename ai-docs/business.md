# Business notes (AI)

## Index of human docs (managed)

- docs/business.md § Business — L1-16 (16 lines)
- docs/business.md § Purpose and problems solved — L17-22 (6 lines)
- docs/business.md § Parts — L23-27 (5 lines)
- docs/business.md § Users — L28-38 (11 lines)
- docs/business.md § Scope of 0.0.1 — L39-47 (9 lines)
- docs/business.md § Scope of 0.1.0 — L48-55 (8 lines)
- docs/business.md § Scope of 0.2.0 — L56-64 (9 lines)
- docs/business.md § Scope of 0.3.0 — L65-71 (7 lines)
- docs/business.md § Out of scope (0.3.0) — L72-78 (7 lines)
- docs/business.md § Key decisions — L79-93 (15 lines)
- docs/business.md § Out of scope (0.0.1) — L94-101 (8 lines)
- docs/business.md § Out of scope (0.2.0) — L102-109 (8 lines)
- docs/business.md § Known limitations (expected) — L110-118 (9 lines)
- docs/business.md § Quality requirements — L119-121 (3 lines)
- docs/business-broker.md § Business: broker — L1-4 (4 lines)
- docs/business-broker.md § What it keeps — L5-12 (8 lines)
- docs/business-broker.md § Who uses it — L13-18 (6 lines)
- docs/business-broker.md § Requirements — L19-37 (19 lines)
- docs/business-broker.md § Security — L38-45 (8 lines)
- docs/business-broker.md § Known limitations (expected) — L46-52 (7 lines)
- docs/business-plugin.md § Business: Maven plugin — L1-4 (4 lines)
- docs/business-plugin.md § Scope of analysis — L5-9 (5 lines)
- docs/business-plugin.md § Requirements — L10-22 (13 lines)
- docs/business-plugin.md § Decisions — L23-27 (5 lines)
- docs/business-plugin.md § Out of scope for the plugin in 0.0.1 — L28-31 (4 lines)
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
- docs/business-map.md § Outages and severity (0.3.0) — L23-28 (6 lines)
- docs/business-map.md § Decisions — L29-37 (9 lines)
- docs/business-map.md § Known limitations — L38-42 (5 lines)
- docs/business-distribution.md § Business: example and Maven Central — L1-4 (4 lines)
- docs/business-distribution.md § Example — L5-8 (4 lines)
- docs/business-distribution.md § Maven Central — L9-12 (4 lines)
- docs/business-distribution.md § Decisions — L13-18 (6 lines)
- docs/business-distribution.md § Known limitations — L19-22 (4 lines)
- docs/business-storage.md § Business: database engines (0.3.0) — L1-4 (4 lines)
- docs/business-storage.md § Requirements — L5-11 (7 lines)
- docs/business-storage.md § Decisions — L12-20 (9 lines)
- docs/business-storage.md § Known limitations — L21-27 (7 lines)
- docs/business-history.md § Business: audit history (0.3.0) — L1-4 (4 lines)
- docs/business-history.md § Requirements — L5-9 (5 lines)
- docs/business-history.md § Decisions — L10-14 (5 lines)
- docs/business-history.md § Known limitations — L15-17 (3 lines)

## Requirement map

- REQ-001..006, REQ-008..009, REQ-031 broker, 0.0.1 (implemented). File: docs/business-broker.md. REQ-005 rewritten at 0.3.0: database chosen by the operator (REQ-062); PostgreSQL only in 0.0.1 to 0.2.0.
- REQ-007, REQ-030 broker, rewritten at 0.1.0 (implemented). File: docs/business-broker.md.
- REQ-010..014, REQ-016..017, REQ-032 plugin, 0.0.1 (implemented). File: docs/business-plugin.md.
- REQ-015 plugin configuration, 0.0.1 implemented; restated at 0.1.0 with the opt-in (implemented). File: docs/business-plugin.md.
- REQ-018..028 verification, 0.0.1 (implemented). File: docs/business-verification.md.
- REQ-029 Java quality gates, 0.0.1 (implemented). File: docs/business.md.
- REQ-033..038 accounts and roles (implemented 0.1.0). File: docs/business-access.md.
- REQ-039..040 configuration page (implemented 0.1.0). File: docs/business-ui.md. REQ-039 read-only start-up part superseded by REQ-051 (implemented 0.2.0).
- REQ-041..042 container image and its publication (implemented 0.1.0). File: docs/business-broker.md. REQ-042 push proven only at the first v* tag.
- REQ-043..045 HTTPS, no credential in clear (implemented 0.1.0). File: docs/business-broker.md.
- REQ-046..052 start and administration, 0.2.0 (implemented 0.2.0). File: docs/business-start.md. REQ-046 double click, 047 database set-up (rewritten 0.3.0: engine first, REQ-062), 048 database shown (signed-in users see details; anonymous visitors see only connected yes/no), 049 no-database mode (still valid: REQ-064 relies on it), 050 command-line parity, 051 every setting in the interface (supersedes REQ-039 read-only part), 052 local settings file.
- REQ-053..059 aliases, interaction map, faulty services, API, MCP, 0.2.0 (implemented 0.2.0). File: docs/business-map.md. REQ-053 alias annotation, 054 provider accepts alias, 055 map, 056 faulty marking, 057 notifications, 058 REST API, 059 MCP.
- REQ-060..061 Maven Central at release, example folder, 0.2.0 (implemented 0.2.0; REQ-060 never run, proven at the first v* tag; REQ-061 README link pending the Documenter). File: docs/business-distribution.md.
- REQ-062..064 database engines, in-memory store, database created when missing (implemented 0.3.0). File: docs/business-storage.md. REQ-062 extends REQ-005; DynamoDB credentials per architecture answer; REQ-064 memory refused off loopback (architecture answer).
- REQ-065..067 outage endpoint, severity rule (caller side only), `@ContractProvider` severity (implemented 0.3.0). File: docs/business-map.md.
- REQ-068 plugin publishes the call severity (implemented 0.3.0). File: docs/business-plugin.md.
- REQ-069..070 audit history of outages and broken contracts (implemented 0.3.0). File: docs/business-history.md.
- REQ-071 TLS for a remote database address, opt-out by flag, variable or set-up option (implemented 0.3.0; added during the development as a user request, not in the PLAN). File: docs/business-storage.md. Needs a Rust test annotated `// covers: REQ-071` (see Status).
- Next free ID: REQ-072.

## Decisions (0.3.0)

- User request for 0.3.0 taken as one version (all three items). Batches suggested at release (done in roadmap_tasks at release).
- "sqllight" read as SQLite; "no db (memory db)" read as an in-memory store (MINOR). "Database" for Cassandra = keyspace, DynamoDB = table set, Redis = key namespace, SQL engines = database or schema (MINOR, REQ-063). Creation needs rights on the account; without them the connection is refused and the broker stays in the no-database state (MINOR, REQ-063).
- Switching engine or database does not move data (MINOR, out of scope).
- REQ-005 (PostgreSQL only) rewritten to the new storage rule at STATUS. REQ-049 is NOT superseded: REQ-064 keeps its refusal when nothing is chosen. REQ-047 rewritten to "engine first" (MINOR, consistent with REQ-062).
- Outage endpoint is REST only; MCP not extended in 0.3.0 (MINOR, assumption). It marks the service faulty with a team token covering it (MINOR, REQ-058 rule). Answer is the JSON the user gave (MINOR).
- Affected components = direct neighbours on the map in both directions (MINOR, consistent with REQ-057). `affectedFunctionality.type`: consumer when the affected service calls the down service, producer when the down service calls it (MINOR).
- Q1 answered by the user ("callers only"): severity read on the caller side only. Callee always WARNING. Rewrites REQ-066, REQ-067. Component both ways: once, higher severity (MINOR).
- Q2 answered by the user ("extra choice"): memory is one more start-up choice (REQ-064, REQ-062); with nothing chosen the REQ-049 refusal stays. Label "memory (no database server)" (MINOR).
- Architecture answers: (a) DynamoDB uses only the AWS default credential chain; no cloud secret stored; set-up asks region and optional endpoint URL (REQ-062). (b) Memory store refused on any non-loopback listener (REQ-064).
- Client definitions published before 0.3.0 count as HIGH (MINOR, REQ-068).
- History: declarations and fault set/clear (REQ-069) and failed verification runs (REQ-070); no deletion, no time limit (MINOR).
- REQ-071 (user request during the development, after STATUS list): remote database address (flag or variable) must use TLS unless explicitly opted out. Code has the opt-out on the command line, as variable and on the set-up screen (src/config.rs, src/admin.rs, src/store/provision.rs); the human doc names all three (MINOR: the set-up option is read from code, not from the user).

## Status

- 0.0.1: all requirements implemented (REQ-001 to REQ-032).
- 0.1.0: REQ-007, REQ-030, REQ-033 to REQ-045, REQ-015 implemented.
- 0.2.0: REQ-046 to REQ-061 implemented. REQ-060 pipeline never run (proven at first v* tag). REQ-061 README link pending the Documenter.
- 0.3.0: PLAN, REFINE (x2) and STATUS done. REQ-062 to REQ-070 implemented (STATUS). REQ-071 implemented during the development (user request); the Principal Engineer must add a test `// covers: REQ-071`, otherwise feature coverage fails: then the line goes back to (planned) and the report says so.
- Index refreshed by hand at STATUS (no shell); the command should run scripts/doc-index.sh to confirm.

## Open questions

- none.

## Risks

- Six engines plus outage endpoint, severity, two histories in one version: large version; each engine needs its own test setup in CI (residual).
- Severity semantics: the caller-side rule reverses the earlier direction rule; a wrong default changes what teams see.
- Audit history grows without limit (assumption); no retention policy.
- Remote database without TLS possible by explicit opt-out (REQ-071); accepted by the user's design.
- Outage declaration by a token covering the service is the only check (REQ-031 rule).
- Earlier risks (0.2.0, 0.1.0) stay: faulty marks can stay set; database password on disk (REQ-052); Maven Central depends on owner prerequisites; initial admin public until changed; no login rate limit; untrusted accounts read the REST API (accepted).

## Rejected ideas (0.3.0)

- Transitive impact chains (only direct neighbours, as REQ-057). Automatic outage detection (the broker never detects). Moving data between engines (out of scope). Outage endpoint in MCP (not requested; postponed).

## Future work (for the roadmap)

- Outage endpoint in MCP; transitive impact chains; moving data between engines; history retention and deletion policy; engine-specific durability notes; a TLS rule for database values kept in the settings file (to confirm in code).

## Earlier decisions (0.2.0, kept)

- Double-click interface is the broker's own web page opened in the browser (Q1 answered: browser); no native window.
- No database is a state: the broker stays up, warns, refuses API and MCP calls (REQ-049).
- Settings editable in the interface, saved to a local settings file; database settings take effect at once after the connection test; other start-up settings at the next start (REQ-051, REQ-052).
- Environment variables override the settings file (REQ-041).
- Database password in the settings file, protected by file permissions only (MINOR).
- `@ContractServiceName` on the application class; alias unique in the broker (MINOR, REQ-053). `@ContractProvider` accepts name or alias (REQ-054).
- Map = latest published client definitions, lines caller to callee (REQ-055). Faulty is a signal only (REQ-057).
- Red = direct callers; yellow = direct dependencies (MINOR, REQ-057). Faulty set by writer or admin on the page (REQ-040), or by API and MCP with a covering team token (REQ-056, REQ-058).
- MCP with the same operations and token rules as the REST API (REQ-059). Public wording "assistants and tools that speak MCP".
- Maven Central: publication only from `v*` tags, signed (REQ-060); feasible through the Sonatype Central Portal, needs owner prerequisites (assumption).
- Example in `example/`, linked from README (REQ-061).
- Launcher: plain executable on macOS and Windows; HTTPS on loopback with a locally generated certificate, the one exception to the no-self-signed rule (REQ-044 to REQ-046; user answers, ADR-082 to ADR-084).

## Earlier decisions (0.1.0 and 0.0.1, kept)

- Four fixed roles (untrusted, reader, writer, admin); custom roles future work (user answer Q1).
- Only the web page needs a sign-in; REST reads stay open (user answer Q2). Accepted risk: untrusted accounts read the REST API.
- One write token per team (user answer Q3); shown once.
- HTTPS when a certificate and key are given (REQ-043); plain HTTP on loopback only otherwise (REQ-044); no self-signed generation.
- Plugin option `contractbroker.allowInsecureHttp` kept (REQ-015, REQ-045).
- Initial administrator `admin` / `password` with forced change at first sign-in (REQ-038).
- Temporary passwords by administrator reset only; passwords at least 12 characters (REQ-034, MINOR).
- Registration open to anyone who reaches the broker; new account is untrusted (REQ-033).
- Writers manage teams, tokens and grants; admin manages users and roles (REQ-036, MINOR).
- Disable, not delete, accounts; last enabled admin cannot be demoted or disabled (REQ-035, REQ-037).
- Container image: environment-only settings, GHCR, tags = version, `latest` for newest release (REQ-041, REQ-042).
- Feature coverage of REQ-041/042 by Rust tests that read the Dockerfile and workflow (MINOR).
- README: What the project is, Installation, Usage, Documentation, License; poem at the end of License (rule 5).
- Future work kept for the roadmap: custom roles, single sign-on, e-mail confirmation, two-factor sign-in, password policy beyond length, login rate limit, login for REST reads, automatic certificate issuance, certificate reload, custom CA for the plugin, other registries and multi-architecture images, Gradle, Spring Boot 2.x, other HTTP libraries, gRPC/GraphQL, runtime verification.
