# Architecture notes (AI)

## Index of human docs (managed)

- docs/architecture.md § Architecture — L1-9 (9 lines)
- docs/architecture.md § Component map — L10-26 (17 lines)
- docs/architecture.md § Sub-documents — L27-33 (7 lines)
- docs/architecture.md § Main technical decisions — L34-45 (12 lines)
- docs/architecture-broker.md § Architecture: broker — L1-4 (4 lines)
- docs/architecture-broker.md § Components — L5-18 (14 lines)
- docs/architecture-broker.md § Data flow of a write — L19-26 (8 lines)
- docs/architecture-broker.md § Data model (PostgreSQL, migrations embedded in the binary) — L27-39 (13 lines)
- docs/architecture-broker.md § REST API (JSON, base path `/api/v1`) — L40-62 (23 lines)
- docs/architecture-broker.md § Web page (REQ-007) — L63-66 (4 lines)
- docs/architecture-broker.md § Administration (CLI, no HTTP admin API) — L67-75 (9 lines)
- docs/architecture-broker.md § Non-functional points of the broker — L76-82 (7 lines)
- docs/architecture-broker.md § Decisions — L83-95 (13 lines)
- docs/architecture-plugin.md § Architecture: Maven plugin — L1-4 (4 lines)
- docs/architecture-plugin.md § Modules — L5-16 (12 lines)
- docs/architecture-plugin.md § Analysis approach (bytecode, static) — L17-32 (16 lines)
- docs/architecture-plugin.md § Client definition (wire format, `schemaVersion` 1) — L33-36 (4 lines)
- docs/architecture-plugin.md § Publication goal (after the build, REQ-010, REQ-016) — L37-44 (8 lines)
- docs/architecture-plugin.md § External API files (REQ-009, REQ-019) — L45-50 (6 lines)
- docs/architecture-plugin.md § Verification goal (test time, REQ-018 to REQ-024, REQ-026) — L51-58 (8 lines)
- docs/architecture-plugin.md § Breaking-change rules (REQ-025), in `contract-core` — L59-62 (4 lines)
- docs/architecture-plugin.md § Configuration in the POM (REQ-015) — L63-66 (4 lines)
- docs/architecture-plugin.md § Decisions — L67-81 (15 lines)
- docs/architecture-plugin.md § Risks and limits (for the roadmap) — L82-87 (6 lines)
- docs/architecture-security.md § Architecture: security — L1-2 (2 lines)
- docs/architecture-security.md § Assets — L3-9 (7 lines)
- docs/architecture-security.md § Threat model (summary, STRIDE) — L10-26 (17 lines)
- docs/architecture-security.md § Controls in detail — L27-37 (11 lines)
- docs/architecture-security.md § Supply chain — L38-43 (6 lines)
- docs/architecture-security.md § Residual risks — L44-48 (5 lines)
- docs/architecture-quality.md § Architecture: quality and dependencies — L1-2 (2 lines)
- docs/architecture-quality.md § Non-functional targets (0.0.1) — L3-19 (17 lines)
- docs/architecture-quality.md § Testing approach — L20-26 (7 lines)
- docs/architecture-quality.md § Continuous integration — L27-30 (4 lines)
- docs/architecture-quality.md § Crate and library shortlist — L31-73 (43 lines)
- docs/architecture-quality.md § MSRV and toolchain — L74-77 (4 lines)

Refresh with `scripts/doc-index.sh <files>` after any change of a managed doc.

## Sub-documents (ai-docs)

- ai-docs/architecture-plan-0.0.1.md — ordered implementation steps for the Principal Engineer, with the tests and the REQ ids of each step, Swagger and external-file steps included (PLAN 0.0.1, REFINE 1; archived in the release snapshot after release).

## Status

- 0.0.1: PLAN done, REFINE 1 done (Q-A, Q-B, Q-C answered; ADR-030 to ADR-033), REFINE 2 done (user-approved verify rule, ADR-034; deviations recorded as ADR-035 to ADR-040). Implementation done by the Principal Engineer: REQ-001..032 built and tested (state and figures in ai-docs/code.md).

## Open questions

- none. Answers recorded: Q-A Swagger 2.0 accepted and converted (ADR-030); Q-B external file owned by each consumer (ADR-031); Q-C publication version as it is (ADR-032); REFINE 2: declared POM file read first in verify, no fallback (ADR-034).

## Technical decisions (TECHNICAL, decided here)

- Plain HTTP to a non-loopback broker refused by the plugin unless `contractbroker.allowInsecureHttp=true` (addition to REQ-015; PM to note).
- Branch detection: property `contractbroker.branch`, else `.git/HEAD`; undetermined means no publish plus warning.
- Token env variable `CONTRACTBROKER_TOKEN`, property `contractbroker.token` allowed (REQ-015).
- External files: size limit 10 MiB in the plugin (before parsing) and in the broker body limit (10 MiB default); parsing with the swagger-parser reader and safe Jackson YAML (generic trees, no object construction).
- Conversion warnings are logged by the plugin; the warnings name the converted parts (types, `#/definitions/` to `#/components/schemas/`). Exact change list to verify on fixtures (Swagger 2.0 JSON and YAML).
- Broker-side Swagger 2.0 conversion postponed (no Rust converter in the shortlist); raw REST callers convert first. Future work.

## ADRs (id — context — choice — alternatives — reason)

- ADR-001 Broker language — required Rust, edition 2024 — Rust binary in repo root — none — user decision.
- ADR-002 Web framework — need async HTTP with middleware — axum 0.8 — actix-web, rocket — tokio-native, tower middleware, maintained by tokio.
- ADR-003 Database access — async PostgreSQL, migrations — sqlx 0.9 with runtime (non-macro) queries, `migrate` embedded — diesel, SeaORM, tokio-postgres — no DB needed to compile; embedded migrations; plain SQL reviewable.
- ADR-004 DB tests — coverage gate needs DB code tested locally and in CI — testcontainers PostgreSQL (Docker) — shared CI service only, fake in-memory store only — same code path as production; works on laptop and runner.
- ADR-005 Token storage — write tokens must not be stored in clear — 256-bit random, `cbt_` prefix, SHA-256 hash stored, lookup by hash — plain text (refused), argon2 (no benefit for random tokens) — cheap per request, indexed.
- ADR-006 Administration — team/grant/token management — CLI subcommands on the broker host, no admin HTTP API, no login — admin REST API with admin credential, web admin page — smaller attack surface; no login is out of scope; API later if asked.
- ADR-007 Revocation — REQ-030 "refused at once" — check revoked_at on each request, no cache — cached token store — correctness over one query.
- ADR-008 Latest version — REQ-022 fallback — earliest first publication, most recent first — semver order — not all teams use semver; stable under re-publish.
- ADR-009 Deployments — REQ-003 — version must be published first (422 otherwise) — free-form deployment — avoids dangling references.
- ADR-010 Definitions format — REQ-001/002 — endpoints: OpenAPI 3.x JSON stored as jsonb; clients: own JSON `schemaVersion` 1 with OpenAPI schema objects for bodies and responses — OpenAPI for clients (no standard), custom per-field model — one comparison model for both directions.
- ADR-011 YAML — configuration and external files — plugin converts YAML to JSON, broker accepts JSON only — YAML parser in Rust (serde_yaml unmaintained) — keeps broker parser small.
- ADR-012 Broker validation of OpenAPI — need reject garbage — structural check (object, `openapi` starts with "3."; a Swagger 2.0 object, `swagger` key, is refused with a message) — full validation with oas3 — full check on the plugin side with swagger-parser; broker light.
- ADR-013 Counterpart resolution — REQ-020..022 — broker resolves deployed-else-latest and returns the document with `version` and `source` — plugin resolves itself (more calls, more logic in Java) — one answer, consistent with the web page.
- ADR-014 Web page — REQ-007 read-only — askama server-rendered HTML, no JavaScript, CSP — SPA framework — no build chain, smaller attack surface.
- ADR-015 Java analysis — "analyses the built project" — bytecode with ASM 9.11 — Spoon/JavaParser (sources), Spring runtime context (REQ-027 forbids), annotation processor (inside compiler), ClassFile API (JDK 22+, not target 17) — built output, no sources needed, no code run.
- ADR-016 Class loading — security and no side effects — read bytes with ASM only, never a ClassLoader — reflection-based loading — no static initialiser of the analysed project runs.
- ADR-017 Symbolic evaluation depth — REQ-028 — per method + helper calls depth 3; unknown otherwise — full interprocedural analysis — predictable; unknown is reported, not guessed.
- ADR-018 Breaking rules placement — REQ-025 — in `contract-core`, pure functions over OpenAPI and client definition — inside analysis module — testable without Maven/ASM.
- ADR-019 OpenAPI generation — REQ-011 — swagger-models objects (2.2.55 as built, ADR-037), Jackson output — hand-written JSON — typed, less bug-prone.
- ADR-020 Plugin HTTP — minimal dependencies — JDK `java.net.http` + Jackson — OkHttp, Apache HttpClient — no extra dependency; TLS from JDK.
- ADR-021 Plugin goals — REQ-010, REQ-018 — `publish` at `package`, `verify` at `test` (after surefire), both in-process, no fork — `install`/`verify` phases — the two moments of the business text.
- ADR-022 Module split — parallel work, JaCoCo per module, dependency direction — 4 modules: core, analysis, broker-client, maven-plugin; a fifth, contract-annotations, added in 0.0.1 (ADR-035) — one module (too much mixed), more modules (overhead).
- ADR-023 Publication data model — REQ-008 time per publish, REQ-004 who wrote — `publications` table plus versions table — only current state (loses history).
- ADR-024 Findings storage — REQ-026 — `verification_runs` + `verification_findings`; `ignore` not sent — store everything — noise; `ignore` means not checked.
- ADR-025 Path parameters — REQ-025 wording — compared by position — by name — renaming a template variable does not change the URL.
- ADR-026 Insecure transport — token confidentiality — refuse http to non-loopback unless opted in — warn only — a token on the wire is a leak; warning is easy to miss.
- ADR-027 Fail-safe defaults — business "strict by default" — each check `fail`, `ignore` only on purpose — warn default — per business rule.
- ADR-028 Test fixtures — Spring analysis needs real annotations — compiled at test time with javax.tools, Spring Web test-scope — committed class files (binary, stale) — always fresh, no binaries in git.
- ADR-029 Quality gates Java — business REQ-029 — JUnit 5, JaCoCo 0.8.16 line gate 85 via `scripts/java-coverage.sh`, Java test sources annotated — none — same gates as Rust.
- ADR-030 Swagger 2.0 conversion (REQ-009; user answer Q-A "Also Swagger 2.0") — external files may be OpenAPI 3.0/3.1 or Swagger 2.0, JSON or YAML; the broker stores OpenAPI 3.x only — conversion in `contract-core` on the plugin side with `io.swagger.parser.v3:swagger-parser-v2-converter` (same version family as the parser, 2.1.49, Apache-2.0), run before the upload; the broker refuses a Swagger 2.0 object with 422 — conversion in the broker (needs a Rust converter: none in the shortlist, large custom work, postponed to future work); manual conversion by teams (more work) — the plugin is the only client that reads external files in 0.0.1; the broker format stays one; conversion may change types and names, users are told by warnings and documentation.
- ADR-031 External file ownership (REQ-009; user answer Q-B "Each consumer") — stored per consuming service, version and provider; `external_swaggers` keyed by (service, version, provider) — per provider writable by any team (breaks REQ-031 scope) — per provider writable by one owner team (needs an admin setting, not in the business rules) — the scope of REQ-031 is a service; the consumer's calls are what the file validates.
- ADR-032 Publication version (REQ-032; user answer Q-C "Maven version as is") — the Maven project version as it is, `-SNAPSHOT` included, in publish, verify and deployments — strip `-SNAPSHOT` (a snapshot and its release would collide; loses the Maven identity) — matches the build identity; last publish wins makes repeated snapshot builds work; the version pattern accepts `-` and `.`; `+` is not accepted (Maven versions with `+` are refused with 422, a known limit).
- ADR-033 External file declaration (technical, REQ-009/REQ-015) — the publish goal uploads the files declared in the POM (`externalSwaggers`: provider name to file path) after endpoints and clients — manual upload with curl (files outside the build, easy to forget) — the team declares its files with its build; a failed read or conversion fails the publish and uploads nothing of that file.
- ADR-034 Verify reads declared external files first (user-approved, REQ-009, REQ-019, REQ-024) — for each external provider the build calls that has a file in `externalSwaggers`, verify reads and converts the file in the project before any broker call; the POM file wins over the broker's stored file; an unusable declared file (unreadable, unconvertible, over 10 MiB) gives a `brokenContract` finding for each call to that provider, its mode applies, and the stored file is not used instead (no fallback); the stored file is read only when no file is declared — broker file wins (the first build of a new version is unchecked; a stored file may be stale) — fallback to the stored file on an unusable declared file (hides a broken build) — the file of this build is the one that is true for this build; the check also runs when the broker is unreachable.
- ADR-035 Fifth module `contract-annotations` (deviation from ADR-022) — analysed projects must depend on `@ContractProvider` without taking the analysis, ASM or the Swagger libraries — a separate jar holding only the annotation, no dependency — annotation in contract-analysis (pulls ASM and the analysis into the project's classpath), annotation in contract-core (pulls Jackson and the Swagger parser) — the smallest dependency a project can take.
- ADR-036 One active write token per team (REQ-030 "one write token per team") — partial unique index `api_tokens_active` on `api_tokens(team_id) WHERE revoked_at IS NULL`: a second active token is refused by the database, also under concurrent issue — several active tokens per team (rotation without a gap) — a check in code only (race-prone) — rotation is revoke then issue, with a short gap.
- ADR-037 Dependency versions as built (technical, deviations from the shortlist) — testcontainers 0.27.3 through testcontainers-modules 0.15.0, which pins it (0.28.0 of the shortlist not used); swagger-models 2.2.55 transitive of swagger-parser-v3 2.1.49, not declared directly (ADR-019 amended); the Swagger 1.x reader (swagger-compat-spec-parser) excluded in contract-core — overriding the versions (diverges from what the parser and the module release pin) — the versions the libraries pin together; Swagger 1.x is not accepted and its tree is large.
- ADR-038 Body limit in the handler, after the token check (technical) — a write's body must not cost memory before the client is known — `to_bytes` with the limit after `auth`; 413 only for authenticated writes; every accepted write still has the 10 MiB limit — a tower-http limit layer in front of the routes (413 before 401) — an unauthenticated client gets 401 with no body read.
- ADR-039 Data model additions (technical, REQ-004, REQ-008) — `deployments.token_id` (who deployed the current row) and `service_versions.seq` (bigserial, insertion order) added in migration 0001 — a deployment history table (more code, not in the business rules) — the current row keeps its writer; the insertion order is stable.
- ADR-040 Test jar of contract-analysis not deployed (technical, ADR-029) — the fixtures in `contract-analysis/src/fixtures/java` are added as test sources of analysis and plugin by build-helper 3.8.0 — a test-jar artefact with its own classifier (one more artefact to deploy and version) — no consumer outside the build needs the fixtures.

## Component map

See docs/architecture.md (diagram) and the sub-documents. Rust modules: config, model, store, auth, api, definitions, resolve, web, admin. Java modules: contract-annotations (ADR-035), contract-core (reads JSON/YAML OpenAPI and converts Swagger 2.0), contract-analysis, contract-broker-client, contract-maven-plugin.

## NFR targets

See docs/architecture-quality.md § Non-functional targets (not measured).

## Crates

See docs/architecture-quality.md § Crate and library shortlist (versions, licences, reasons for rejects). New in REFINE 1: `io.swagger.parser.v3:swagger-parser-v2-converter` 2.1.49 (Apache-2.0). Versions as built (testcontainers 0.27.3, swagger-models 2.2.55 transitive, Swagger 1.x reader excluded): ADR-037.

## Risks (for future work)

- Shallow constant propagation: some URLs unresolved (ADR-017).
- Spring Boot 4 Jackson 3 packages: assumption, verify on a fixture.
- Plugin dependency clashes with Maven libraries (no shading), now including the Swagger converter.
- Large first version (business risk), batches set at release.
- Rust MSRV 1.100 vs crate MSRV: verify with `cargo check` (PE).
- Swagger 2.0 conversion may change types or names; only fixture tests check it (ADR-030).
- Raw REST callers must convert Swagger 2.0 themselves (ADR-030); broker-side conversion postponed.
- Maven versions with `+` are refused (ADR-032).
- Swagger converter brings the Swagger 2.0 model dependency: check the tree at coding time (possible clash, ADR-030); the build is not recorded as checked for clashes.
- Verify with no fallback (ADR-034): an unusable declared file fails every call to its provider until the file is fixed (by design; the mode can lower it).
- Plugin Java artefacts are not measured against the Maven runtime of user projects (no shading, ADR-037 context).
