# Architecture notes (AI)

## Index of human docs (managed)

- docs/architecture.md § Architecture — L1-9 (9 lines)
- docs/architecture.md § Component map — L10-29 (20 lines)
- docs/architecture.md § Sub-documents — L30-43 (14 lines)
- docs/architecture.md § Main technical decisions — L44-61 (18 lines)
- docs/architecture-start.md § Architecture: start, database set-up and settings (0.2.0) — L1-4 (4 lines)
- docs/architecture-start.md § Launch — L5-12 (8 lines)
- docs/architecture-start.md § Platforms — L13-22 (10 lines)
- docs/architecture-start.md § Database states — L23-28 (6 lines)
- docs/architecture-start.md § Database set-up (REQ-047, REQ-048) — L29-37 (9 lines)
- docs/architecture-start.md § Settings file and precedence (REQ-051, REQ-052) — L38-46 (9 lines)
- docs/architecture-start.md § Start-up settings in the interface (REQ-051) — L47-53 (7 lines)
- docs/architecture-start.md § Command line (REQ-050) — L54-59 (6 lines)
- docs/architecture-start.md § Security points — L60-67 (8 lines)
- docs/architecture-start.md § Non-functional targets (0.2.0, assumptions, not measured) — L68-74 (7 lines)
- docs/architecture-start.md § Components (Rust) — L75-86 (12 lines)
- docs/architecture-start.md § Tests (for feature coverage) — L87-97 (11 lines)
- docs/architecture-start.md § Known limitations — L98-104 (7 lines)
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
- docs/architecture-map.md § Known limitations — L101-106 (6 lines)
- docs/architecture-distribution.md § Architecture: example and Maven Central (0.2.0) — L1-4 (4 lines)
- docs/architecture-distribution.md § Example (`example/`) — L5-12 (8 lines)
- docs/architecture-distribution.md § Maven Central — L13-25 (13 lines)
- docs/architecture-distribution.md § What the owner must set up before the first release that publishes — L26-35 (10 lines)
- docs/architecture-distribution.md § Pipeline (ADR-080) — L36-41 (6 lines)
- docs/architecture-distribution.md § Decisions — L42-48 (7 lines)
- docs/architecture-distribution.md § Known limitations — L49-53 (5 lines)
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
- docs/architecture-broker.md § Data model (PostgreSQL, migrations embedded in the binary) — L35-48 (14 lines)
- docs/architecture-broker.md § REST API (JSON, base path `/api/v1`) — L49-71 (23 lines)
- docs/architecture-broker.md § Web pages (REQ-007) — L72-75 (4 lines)
- docs/architecture-broker.md § Administration (command line, kept) — L76-83 (8 lines)
- docs/architecture-broker.md § Non-functional points of the broker — L84-92 (9 lines)
- docs/architecture-broker.md § Decisions — L93-105 (13 lines)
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
- docs/architecture-plugin.md § Service alias (0.2.0; REQ-053, REQ-054) — L82-87 (6 lines)
- docs/architecture-plugin.md § Risks and limits (for the roadmap) — L88-93 (6 lines)
- docs/architecture-quality.md § Architecture: quality and dependencies — L1-2 (2 lines)
- docs/architecture-quality.md § Non-functional targets (0.0.1) — L3-19 (17 lines)
- docs/architecture-quality.md § Testing approach — L20-26 (7 lines)
- docs/architecture-quality.md § Continuous integration — L27-30 (4 lines)
- docs/architecture-quality.md § Crate and library shortlist — L31-87 (57 lines)
- docs/architecture-quality.md § MSRV and toolchain — L88-91 (4 lines)
- docs/architecture-security.md § Architecture: security — L1-2 (2 lines)
- docs/architecture-security.md § Assets — L3-13 (11 lines)
- docs/architecture-security.md § Threat model (summary, STRIDE) — L14-42 (29 lines)
- docs/architecture-security.md § Controls in detail — L43-57 (15 lines)
- docs/architecture-security.md § Supply chain — L58-64 (7 lines)
- docs/architecture-security.md § Additions in 0.2.0 — L65-81 (17 lines)
- docs/architecture-security.md § Residual risks — L82-92 (11 lines)
- docs/architecture-transport.md § Architecture: transport and TLS (0.1.0, launcher 0.2.0) — L1-4 (4 lines)
- docs/architecture-transport.md § Two modes, one listener — L5-19 (15 lines)
- docs/architecture-transport.md § Launcher mode (0.2.0) — L20-31 (12 lines)
- docs/architecture-transport.md § Certificate and key — L32-40 (9 lines)
- docs/architecture-transport.md § TLS settings — L41-49 (9 lines)
- docs/architecture-transport.md § Session cookie and credentials — L50-55 (6 lines)
- docs/architecture-transport.md § Plugin — L56-60 (5 lines)
- docs/architecture-transport.md § Container — L61-65 (5 lines)
- docs/architecture-transport.md § Start-up order — L66-72 (7 lines)
- docs/architecture-transport.md § Components (Rust, module `transport`) — L73-85 (13 lines)
- docs/architecture-transport.md § Decisions — L86-97 (12 lines)
- docs/architecture-transport.md § Tests — L98-106 (9 lines)
- docs/architecture-transport.md § Known limitations — L107-113 (7 lines)

Refresh with `scripts/doc-index.sh <files>` after any change of a managed doc.

## Sub-documents (ai-docs)

- ai-docs/architecture-plan-0.2.0.md — PLAN 0.2.0 (not built yet; REFINE 5 applied): answered product questions Q1 (macOS plain executable, ADR-084) and Q2 (launcher HTTPS with a local certificate, ADR-082), TECHNICAL items, migration sketch `0003_map.sql`, ordered steps 1 to 15 for the Principal Engineer, tests per REQ, NFR and security acceptance, risks.
- docs/architecture-start.md, docs/architecture-map.md, docs/architecture-distribution.md (0.2.0, human) — indexed in docs/architecture.md.
- ai-docs/architecture-plan-0.1.0.md — PLAN 0.1.0: components, data model DDL, store operations, ordered steps for the Principal Engineer, test plan, NFR targets, risks (0.1.0 built; REFINE 4 list at its top).
- docs/architecture-transport.md (0.1.0, human; launcher section 0.2.0) — HTTPS mode, plain loopback mode, launcher local certificate, certificate inputs, start-up checks, cookie and headers; indexed in docs/architecture.md.
- ai-docs/architecture-plan-0.0.1.md — ordered implementation steps for the Principal Engineer, with the tests and the REQ ids of each step, Swagger and external-file steps included (PLAN 0.0.1, REFINE 1; archived in the release snapshot after release).

## Status

- 0.0.1: PLAN done, REFINE 1 done (ADR-030 to ADR-033), REFINE 2 done (ADR-034; deviations ADR-035 to ADR-040). Implemented and released (state in ai-docs/code.md).
- 0.1.0: PLAN done (REQ-033 to REQ-045, REQ-007, REQ-015 and REQ-030 rewritten). REFINE 2 (user answer on HTTPS) and REFINE 3 (user decisions: initial `admin`/`password` kept, plain HTTP on loopback only without certificate, no self-signed, plugin opt-in kept) applied. Decisions ADR-041 to ADR-063. No question open. Implemented (state in ai-docs/code.md). REFINE 4 (user accepted the engineer's deviations): ADR-044, ADR-059, ADR-063 amended, human docs updated.
- 0.2.0: PLAN done (REQ-046 to REQ-061; ADR-064 to ADR-084; REFINE 5 applied (Q1, Q2); human docs architecture-start, architecture-map, architecture-distribution; plan in ai-docs/architecture-plan-0.2.0.md). Implemented per the business REQ statuses (REQ-046 to REQ-061). REFINE 6: REQ-048 visibility decided (ADR-085); the code as last read still returns the full database status to every visitor (open for the Principal Engineer). No product question open.

## Open questions

- 0.2.0 Q1 closed (user answer "Plain executable (Recommended)", no extra cost; Terminal opens on macOS): ADR-084.
- 0.2.0 Q2 closed (user answer "Local HTTPS", browser warning accepted; changes the 0.1.0 no-self-signed rule for the launcher only): ADR-082, ADR-083. Safari and the local certificate are to verify on a Mac before release.
- 0.2.0 [TECHNICAL] database settings take effect at once (ADR-068); REQ-051 wording "next start" to align by the product manager.
- Earlier answered (0.1.0): Q1 "The broker should be 100% secure, make it serving https if needed", applied as ADR-059 to ADR-062.

## Technical decisions (TECHNICAL, decided here)

- JavaScript only on the login and configuration pages (ADR-045); read pages stay without JavaScript. The business text "the page calls the broker's REST API" is consistent with this.
- Transport (0.1.0): with a certificate and key the broker serves HTTPS only, TLS 1.3 only, on its one listener (ADR-059); without them it serves plain HTTP only on a loopback IP address and refuses to start on any other (ADR-060); PEM files by path, restart to renew (ADR-061); session cookie always `Secure` (ADR-062).
- Admin API under `/api/v1/admin` with the session cookie (ADR-046); CLI kept (ADR-053).
- Forced password change gate, admin reset sets a temporary password (ADR-049, ADR-050).
- Refinements of 0.1.0 (ADR-044, ADR-059, ADR-063): derived CSRF token; JSON content type and Origin on sign-in and registration; TLS 1.3 by configuration with TLS 1.2 code compiled in through sqlx; HTTP/1.1 only with a 30 s header timeout; disabled accounts lose sessions at once; new password differs from the current one; names start with a letter or digit.
- Team removal is soft (ADR-051); token replacement atomic (ADR-052).
- Session lifetimes: idle 30 min, absolute 12 h (ADR-043).
- No login rate limit in 0.1.0 (ADR-058; residual risk, future work).
- Container: distroless nonroot runtime, `linux/amd64`, port 8443 with a mounted certificate and key, GHCR tags version and latest (ADR-054, ADR-055, ADR-061).
- Dependencies: new Rust crates `argon2` 0.6.0 (ADR-042), `tokio-rustls` 0.26.6, `rustls` 0.23.46 (ring, TLS 1.3 only), `rustls-pki-types` 1.16.0, `hyper-util` 0.1.21 (ADR-059), and `rcgen` 0.14.10 (tests; from 0.2.0 also the launcher's local certificate, ADR-083); no cookie crate, no `subtle` (ADR-044).

## ADRs (id — context — choice — alternatives — reason)

- ADR-001 Broker language — required Rust, edition 2024 — Rust binary in repo root — none — user decision.
- ADR-002 Web framework — need async HTTP with middleware — axum 0.8 — actix-web, rocket — tokio-native, tower middleware, maintained by tokio.
- ADR-003 Database access — async PostgreSQL, migrations — sqlx 0.9 with runtime (non-macro) queries, `migrate` embedded — diesel, SeaORM, tokio-postgres — no DB needed to compile; embedded migrations; plain SQL reviewable.
- ADR-004 DB tests — coverage gate needs DB code tested locally and in CI — testcontainers PostgreSQL (Docker) — shared CI service only, fake in-memory store only — same code path as production; works on laptop and runner.
- ADR-005 Token storage — write tokens must not be stored in clear — 256-bit random, `cbt_` prefix, SHA-256 hash stored, lookup by hash — plain text (refused), argon2 (no benefit for random tokens) — cheap per request, indexed.
- ADR-006 Administration — team/grant/token management — CLI subcommands on the broker host, no admin HTTP API, no login — admin REST API with admin credential, web admin page — smaller attack surface; no login is out of scope; API later if asked. (0.1.0: "no admin HTTP API / no login" superseded by ADR-046; the CLI stays.)
- ADR-007 Revocation — REQ-030 "refused at once" — check revoked_at on each request, no cache — cached token store — correctness over one query.
- ADR-008 Latest version — REQ-022 fallback — earliest first publication, most recent first — semver order — not all teams use semver; stable under re-publish.
- ADR-009 Deployments — REQ-003 — version must be published first (422 otherwise) — free-form deployment — avoids dangling references.
- ADR-010 Definitions format — REQ-001/002 — endpoints: OpenAPI 3.x JSON stored as jsonb; clients: own JSON `schemaVersion` 1 with OpenAPI schema objects for bodies and responses — OpenAPI for clients (no standard), custom per-field model — one comparison model for both directions.
- ADR-011 YAML — configuration and external files — plugin converts YAML to JSON, broker accepts JSON only — YAML parser in Rust (serde_yaml unmaintained) — keeps broker parser small.
- ADR-012 Broker validation of OpenAPI — need reject garbage — structural check (object, `openapi` starts with "3."; a Swagger 2.0 object, `swagger` key, is refused with a message) — full validation with oas3 — full check on the plugin side with swagger-parser; broker light.
- ADR-013 Counterpart resolution — REQ-020..022 — broker resolves deployed-else-latest and returns the document with `version` and `source` — plugin resolves itself (more calls, more logic in Java) — one answer, consistent with the web page.
- ADR-014 Web page — REQ-007 read-only — askama server-rendered HTML, no JavaScript, CSP — SPA framework — no build chain, smaller attack surface. (0.1.0: read pages unchanged; login and configuration pages use JavaScript, ADR-045.)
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
- ADR-026 Insecure transport (plugin; amended at 0.1.0, broker side in ADR-059 to ADR-062) — token confidentiality — the plugin refuses http to a non-loopback broker unless `contractbroker.allowInsecureHttp=true`, kept at 0.1.0 (REQ-015; the one exception to REQ-045) — warn only — a token on the wire is a leak; warning is easy to miss.
- ADR-027 Fail-safe defaults — business "strict by default" — each check `fail`, `ignore` only on purpose — warn default — per business rule.
- ADR-028 Test fixtures — Spring analysis needs real annotations — compiled at test time with javax.tools, Spring Web test-scope — committed class files (binary, stale) — always fresh, no binaries in git.
- ADR-029 Quality gates Java — business REQ-029 — JUnit 5, JaCoCo 0.8.16 line gate 85 via `scripts/java-coverage.sh`, Java test sources annotated — none — same gates as Rust.
- ADR-030 Swagger 2.0 conversion (REQ-009; user answer Q-A "Also Swagger 2.0") — external files may be OpenAPI 3.0/3.1 or Swagger 2.0, JSON or YAML; the broker stores OpenAPI 3.x only — conversion in `contract-core` on the plugin side with `io.swagger.parser.v3:swagger-parser-v2-converter` (same version family as the parser, 2.1.49, Apache-2.0), run before the upload; the broker refuses a Swagger 2.0 object with 422 — conversion in the broker (needs a Rust converter: none in the shortlist, large custom work, postponed to future work); manual conversion by teams (more work) — the plugin is the only client that reads external files in 0.0.1; the broker format stays one; conversion may change types and names, users are told by warnings and documentation.
- ADR-031 External file ownership (REQ-009; user answer Q-B "Each consumer") — stored per consuming service, version and provider; `external_swaggers` keyed by (service, version, provider) — per provider writable by any team (breaks REQ-031 scope) — per provider writable by one owner team (needs an admin setting, not in the business rules) — the scope of REQ-031 is a service; the consumer's calls are what the file validates.
- ADR-032 Publication version (REQ-032; user answer Q-C "Maven version as is") — the Maven project version as it is, `-SNAPSHOT` included, in publish, verify and deployments — strip `-SNAPSHOT` (a snapshot and its release would collide; loses the Maven identity) — matches the build identity; last publish wins makes repeated snapshot builds work; the version pattern accepts `-` and `.`; `+` is not accepted (Maven versions with `+` are refused with 422, a known limit).
- ADR-033 External file declaration (technical, REQ-009/REQ-015) — the publish goal uploads the files declared in the POM (`externalSwaggers`: provider name to file path) after endpoints and clients — manual upload with curl (files outside the build, easy to forget) — the team declares its files with its build; a failed read or conversion fails the publish and uploads nothing of that file.
- ADR-034 Verify reads declared external files first (user-approved, REQ-009, REQ-019, REQ-024) — for each external provider the build calls that has a file in `externalSwaggers`, verify reads and converts the file in the project before any broker call; the POM file wins over the broker's stored file; an unusable declared file (unreadable, unconvertible, over 10 MiB) gives a `brokenContract` finding for each call to that provider, its mode applies, and the stored file is not used instead (no fallback); the stored file is read only when no file is declared — broker file wins (the first build of a new version is unchecked; a stored file may be stale) — fallback to the stored file on an unusable declared file (hides a broken build) — the file of this build is the one that is true for this build; the check also runs when the broker is unreachable.
- ADR-035 Fifth module `contract-annotations` (deviation from ADR-022) — analysed projects must depend on `@ContractProvider` without taking the analysis, ASM or the Swagger libraries — a separate jar holding only the annotation, no dependency — annotation in contract-analysis (pulls ASM and the analysis into the project's classpath), annotation in contract-core (pulls Jackson and the Swagger parser) — the smallest dependency a project can take.
- ADR-036 One active write token per team (REQ-030 "one write token per team") — partial unique index `api_tokens_active` on `api_tokens(team_id) WHERE revoked_at IS NULL`: a second active token is refused by the database, also under concurrent issue — several active tokens per team (rotation without a gap) — a check in code only (race-prone) — rotation is revoke then issue, with a short gap. (0.1.0: the page replaces in one transaction, ADR-052.)
- ADR-037 Dependency versions as built (technical, deviations from the shortlist) — testcontainers 0.27.3 through testcontainers-modules 0.15.0, which pins it (0.28.0 of the shortlist not used); swagger-models 2.2.55 transitive of swagger-parser-v3 2.1.49, not declared directly (ADR-019 amended); the Swagger 1.x reader (swagger-compat-spec-parser) excluded in contract-core — overriding the versions (diverges from what the parser and the module release pin) — the versions the libraries pin together; Swagger 1.x is not accepted and its tree is large.
- ADR-038 Body limit in the handler, after the token check (technical) — a write's body must not cost memory before the client is known — `to_bytes` with the limit after `auth`; 413 only for authenticated writes; every accepted write still has the 10 MiB limit — a tower-http limit layer in front of the routes (413 before 401) — an unauthenticated client gets 401 with no body read.
- ADR-039 Data model additions (technical, REQ-004, REQ-008) — `deployments.token_id` (who deployed the current row) and `service_versions.seq` (bigserial, insertion order) added in migration 0001 — a deployment history table (more code, not in the business rules) — the current row keeps its writer; the insertion order is stable.
- ADR-040 Test jar of contract-analysis not deployed (technical, ADR-029) — the fixtures in `contract-analysis/src/fixtures/java` are added as test sources of analysis and plugin by build-helper 3.8.0 — a test-jar artefact with its own classifier (one more artefact to deploy and version) — no consumer outside the build needs the fixtures.
- ADR-041 Accounts (REQ-033 to REQ-038) — the web page needs sign-in; local accounts in PostgreSQL, one role per account, four fixed roles with a CHECK constraint — external identity (OIDC) now, custom roles now — no new infrastructure; SSO and custom roles are business future work.
- ADR-042 Password hash (REQ-034) — Argon2id through `argon2` 0.6.0 with its default parameters (19 MiB, 2 passes, 1 lane), 16-byte salt from the OS RNG, PHC string stored — bcrypt (72-byte input limit, not memory-hard), scrypt, PBKDF2 — memory-hard, OWASP minimum, RustCrypto maintained, MIT OR Apache-2.0, MSRV 1.85.
- ADR-043 Sessions (REQ-035, REQ-030 revocation style) — opaque 256-bit random value with prefix `cbs_` in cookie `cb_session` (always `Secure`, ADR-062), SHA-256 hash in `sessions`, idle 30 min (touch at most once a minute), absolute 12 h; role and disabled flag read on each request — signed stateless token (JWT) or a session crate (`tower-sessions`) — a disabled user or changed role must take effect at once, which needs a lookup per request; no extra crate.
- ADR-044 CSRF (technical; amended at 0.1.0 implementation) — defence in depth: `SameSite=Strict`; `Content-Type: application/json` required on session writes, sign-in, registration and sign-out included (sign-in and registration: 403 `csrf_failed` otherwise); `Origin` host equal to `Host` when present, on the same routes; the `X-CSRF-Token` is derived, not random: `base64url(SHA-256("contract-broker csrf:" + session token))`, returned by sign-in and `GET /api/v1/session`, only the session's digest stored, compared as digests with `==` — alternatives: a synchronizer token in forms (the API has no forms), `subtle` for constant-time compare (not needed: the compared value is a digest, so timing reveals nothing usable), a random token stored per session (not what was built: the derivation stores no second value); a cross-site page cannot send JSON without a CORS preflight, which the broker never grants.
- ADR-045 Page script (REQ-039, supersedes ADR-014 for the login and configuration pages) — one vanilla JavaScript file `static/app.js`, embedded in the binary, calls the JSON API; CSP `script-src 'self'`; read pages stay without JavaScript — no-JS forms posting to web routes (second implementation of each action), an SPA framework (build chain, many dependencies) — the business asks for a page that calls the API; one API serves the page and operators; no build chain.
- ADR-046 Administration API (REQ-039, supersedes ADR-006 for the page) — routes `/api/v1/session`, `/api/v1/accounts`, `/api/v1/admin/...`, session-protected, rights per route; the command line stays — command line only (the page would have no API) — one implementation for the page and tools; the larger surface is covered by sessions, rights, CSRF, body limits and the audit log lines.
- ADR-047 Rights (REQ-036, REQ-040) — pure function `rights::allows(role, right)` used by every handler; the page hides only as a convenience — a rights table in the database — custom roles later can replace the function's table without touching the handlers.
- ADR-048 Initial administrator (REQ-038; amended at 0.1.0 by the user decision "admin/password anywhere") — created at start-up under a transaction-level advisory lock if no administrator exists, as `admin` with the password `password`, the role `admin` and `must_change_password` set; usable from anywhere the broker is reachable (HTTPS, or plain HTTP on loopback, ADR-060); the password `password` is accepted only while this flag is set and is exempt from the 12-character policy until changed; the flag forces the change before any other action — alternatives: a setup token printed in the log, creation only by the command line (refused by the business wording); the risk that whoever reaches the broker first takes the account is accepted by the user and documented.
- ADR-049 Forced change gate (REQ-038, REQ-040) — while `must_change_password` is set, every session route except reading the session, changing the password and signing out returns 403 `password_change_required` — allow all read routes — the business says "before any other action".
- ADR-050 Administrator password reset (REQ-034) — the administrator sets a temporary password (same policy), the user must change it at the next sign-in, and the user's sessions end — a generated password shown once — both are fine; the chosen one needs no extra output channel.
- ADR-051 Team removal (REQ-039) — soft removal: `teams.removed_at` set, active token revoked, grants deleted, the name stays reserved — hard delete (breaks the foreign keys of the audit rows, REQ-004) — refuse while tokens exist (stricter, more steps for the operator) — the audit trail of publications and runs stays intact.
- ADR-052 Token replacement (REQ-030, amends ADR-036) — the page revokes the active token and issues the new one in one transaction; the partial unique index still refuses a second active token — two requests with a visible gap — inside one transaction no other request sees the gap.
- ADR-053 Command-line recovery (REQ-035, REQ-037) — `contract_broker admin user list|role|enable|disable|set-password`, `admin team remove`; `set-password` reads standard input and sets a temporary password; the last-administrator rule applies — no recovery path (lock-out risk) — shell access to the host is the root of trust, as in ADR-006.
- ADR-054 Container base images and listener (REQ-041, REQ-044; amended at 0.1.0 by ADR-061) — build stage `rust:1-bookworm` (latest stable Rust, glibc of bookworm), `cargo build --release --locked`; runtime `gcr.io/distroless/cc-debian12:nonroot`; `ENTRYPOINT` the binary, `CMD serve`, `CONTRACTBROKER_LISTEN=0.0.0.0:8443`, `EXPOSE 8443`, TLS paths set by ENV to the mounted directory, no certificate or key in the image — `debian:bookworm-slim` (shell and packages, larger), `scratch` with a static musl build (smallest, a second build target) — no shell, no package manager, non-root, glibc matched; without the mounted certificate and key the container stops at start-up (REQ-044).
- ADR-055 Publication (REQ-042) — GitHub Container Registry, `docker/build-push-action` in a `container` job on tags `v*` only, tags `<version>` and `latest` (the newest pushed `v*` tag), `linux/amd64`, `packages: write` on that job only — Docker Hub (needs another account; the business refused it), publishing every push to `main` (cluttered registry) — the repository's own access, no extra account.
- ADR-056 Body limits of the session routes (technical, amends ADR-038 for the new routes) — registration and sign-in read at most 4 KiB, administration at most 16 KiB, each read after the cheap checks that do not need the body — a tower-http layer in front of the routes (413 before 401) — unauthenticated routes need the small limit before any hashing; the body is still read only after the session check where there is one.
- ADR-057 Hashing bounds (technical, NFR) — a semaphore of 4 permits around every Argon2 hash or verify, run on a blocking thread; passwords at most 1024 bytes — unbounded concurrency (about 19 MiB each, a memory denial of service) — bounded memory and no starvation of the async runtime.
- ADR-058 Sign-in refusals and timing (REQ-033, REQ-035) — one 401 `invalid_credentials` for unknown, wrong and disabled accounts; one dummy Argon2 verification for unknown names; no login rate limit in 0.1.0 — a rate limit now (per-address counters are unreliable behind a proxy and need state) — uniform answers and timing; the hash cost is the brake; rate limit is future work.
- ADR-059 HTTPS served by the broker (REQ-043, REQ-045; user answer Q1, "The broker should be 100% secure, make it serving https if needed") — with a certificate and key the broker serves HTTPS itself on its one listener, TLS 1.3 only, through `tokio-rustls` 0.26.6 and `rustls` 0.23.46 with the `ring` provider; accept loop on `hyper-util` 0.1.21 (`server-auto`), handshake timeout 10 s, at most 1024 open connections, graceful stop on SIGINT or SIGTERM, `Strict-Transport-Security: max-age=31536000` in `serve`'s HTTPS mode only (the launcher sends none, ADR-083) — alternatives: a reverse proxy in front (the first plan's default, refused by the user: the broker must be secure on its own); `axum-server` (the same TLS library behind an extra layer; the accept loop, its timeouts and limits are not ours); `native-tls` or OpenSSL (a C library per platform, more dependencies); TLS 1.2 and 1.3 (more code and configurations for clients this project does not need, JDK 17 and current browsers speak 1.3) — reason: one process, one listener and one protocol keep the rule of REQ-043 checkable; TLS 1.3 only is the strictest set the project's clients support; consequence: a client without TLS 1.3 cannot connect (future work if asked). Amended at 0.1.0 implementation: the `rustls` build contains TLS 1.2 code because `sqlx` enables its `tls12` feature (not removable without dropping that feature); the server configuration offers TLS 1.3 only and a test checks a TLS 1.2-only client is refused. HTTP/1.1 only (no HTTP/2), with a 30 s header read timeout that also covers idle kept-alive connections (closes the earlier limitation).
- ADR-060 Plain HTTP only on a loopback address (REQ-044, REQ-045; user decision "HTTP on localhost only" without a certificate) — without a certificate and key the broker listens in plain HTTP only when `CONTRACTBROKER_LISTEN` is a numeric loopback address (`127.0.0.0/8` or `::1`); any other address stops the start-up, before the database is contacted; the check parses the address (no DNS: `localhost` is refused with a message to use `127.0.0.1`); one listener, so no network request reaches a plain listener; no self-signed certificate is generated by `serve` and no option turns the rule off (REQ-044; the launcher is the one exception, ADR-082) — alternatives: a start-up warning and sign-in allowed over plain HTTP (refused by the user, it sends passwords in clear); sign-in refused unless a setting says TLS is in front (refused: a remote plain listener must not exist at all); a per-request peer check (redundant with the bind).
- ADR-061 Certificate and key inputs (REQ-043, REQ-044; technical; amends ADR-054 for the container) — PEM files named by `CONTRACTBROKER_TLS_CERT` (certificate chain, leaf first) and `CONTRACTBROKER_TLS_KEY` (PKCS#8, PKCS#1 or SEC1), both or neither, read once at start-up with `rustls-pki-types` 1.16.0 (PEM parsing); the key must not be readable by group or others on Unix (refused otherwise, message gives the `chmod` fix); the key content is never logged, the file paths are; a key that does not match the certificate, an unreadable or invalid file stops the start-up; no reload, renewal means a restart; the container reads `tls.crt` and `tls.key` from the mounted directory `/run/contract-broker/tls`, the key owned by UID 65532 (the distroless `nonroot` user) — alternatives: key content in environment variables (visible to the process environment and host tools, large values); PKCS#12 (a password in the configuration, more parsing); a file watcher for hot reload (more states; restart is the accepted renewal path); the files are the standard form of certificates from any certificate authority.
- ADR-062 Session cookie always `Secure` (REQ-045; amends ADR-043; supersedes the 0.1.0 setting `CONTRACTBROKER_SECURE_COOKIES`, removed) — `cb_session` carries `Secure` in every mode, so no deployment can send it without the flag — alternative: a setting that turns the flag on (the first plan's option, refused by the business rule); `Secure` only on HTTPS (the plain loopback mode would then store cookies without the flag) — consequence (assumption to verify at release): current Chrome and Firefox accept `Secure` cookies on `http://localhost` and `http://127.0.0.1`; Safari may not, so sign-in in the plain loopback mode of `serve` may fail there (the launcher is HTTPS, ADR-082); HSTS is sent only in HTTPS mode (ADR-059).
- ADR-063 Account and session refinements at 0.1.0 implementation (technical; user accepted the engineer's deviations, REFINE 4) — (a) a new password must differ from the current one (422 `invalid`); (b) usernames, like every name, start with a letter or digit (`model::is_valid`, the reason is the `.`/`..` path segments); (c) disabling an account deletes its sessions at once (not on the next request); (d) data pages (`/`, `/services/{service}`) redirect an account that must change its password to `/config` (303) and send `no-store`; (e) the stylesheet moved from `/style.css` to `/static/style.css`; (f) `app::run` takes the input reader so `admin user set-password` is tested without a process. Reasons: the engineer's deviations, accepted by the user; (b) also matches the `.`/`..` path-segment reason in `model::is_valid`; (c) is the consequence of "a disabled user loses access at once" (REQ-035).
- ADR-064 Double-click start (REQ-046) — no-command launcher in the same binary, loopback HTTPS with a local certificate on 127.0.0.1:8080 (amended by ADR-082), default browser opened with `open` 5.4.5 (MIT) — native window (refused by user: browser), tray app, separate GUI binary — one interface, no GUI toolkit.
- ADR-065 Launcher port — default 127.0.0.1:8080, settings may change it; busy port stops with a message — random free port (address changes at each start) — stable address to bookmark, nothing chosen silently.
- ADR-066 Console on Windows, Terminal on macOS (TECHNICAL) — keep console subsystem so CLI output works; closing the window stops the broker — `windows_subsystem` (hides CLI output), separate GUI artefact (doubles artefacts) — macOS: a plain executable, no bundle (Q1 answered, ADR-084).
- ADR-067 No database is a state (REQ-049) — `store::backend::Backend` holds an optional PgStore behind a tokio RwLock; no store means `StoreError::NoDatabase` → 503 `no_database` on API and MCP (except status and set-up); the launcher starts also when the database is unreachable (reason shown to signed-in users only, ADR-085); `serve` still refuses without a database (containers fail fast, TECHNICAL) — serve starts without DB too (silent in containers).
- ADR-068 Database set-up (REQ-047, REQ-051) — fields → `PgConnectOptions` (no URL string); test = connect with 5 s timeout and `SELECT 1`; save only after the test; then migrations, first administrator, swap of the store; takes effect at once — restart needed (worse UX, a double click again).
- ADR-069 Settings file (REQ-051, REQ-052) — TOML `settings.toml` in the per-user config folder (`directories` 6.0.0, `CONTRACTBROKER_SETTINGS` overrides); precedence flag > env > file > default via clap value source; atomic write, mode 0600 on Unix; password write-only — JSON (no new crate, less readable), OS keyring (not portable), next to the executable (may be read-only).
- ADR-070 Launch token (TECHNICAL, security) — 256-bit random per launcher start, in the opened URL fragment, header `X-Setup-Token` on set-up routes, only while no database is connected; not a cookie; no CORS — none (any local account or web page could point the broker at its own database).
- ADR-071 Loopback Host check (TECHNICAL, security) — the launcher and plain HTTP mode refuse a Host other than the listen address, `localhost:<port>`, `[::1]:<port>` with 403 `forbidden_host`; HTTPS mode unchanged — none (DNS rebinding).
- ADR-072 Start-up settings in the interface (REQ-051) — all except database, validated by the start-up checks before save, applied at next start, env-set values read-only with their source — restart from the interface (no process supervisor exists).
- ADR-073 Administration parity (REQ-050) — `admin fault list|set|clear`, `config show`, `config database set|test` (password from stdin); API `GET/PUT /api/v1/admin/settings`, `PUT /api/v1/admin/settings/database`, set-up `POST /api/v1/setup/database/test`, `PUT /api/v1/setup/database`, `GET /api/v1/status`.
- ADR-074 Service aliases (REQ-053, REQ-054) — `services.alias` (partial unique index); alias and service name share one namespace, checked under an advisory lock (409); `PUT /api/v1/services/{service}/alias` with team token; provider routes (`consumers`, `endpoints/resolve`) accept name or alias; `@ContractServiceName` CLASS retention on TYPE, one per build; publish sends `null` when the annotation is absent — alias in the POM (not the request), alias inside client definitions (schema change), separate alias table (extra joins).
- ADR-075 Map data (REQ-055) — table `service_calls(service, version, provider, calls)` written in the clients publication transaction and backfilled by the migration; map uses the latest version with clients (ADR-008 order); provider matched by name or alias at read time; self-calls and unmatched providers not drawn — parse jsonb at each read (heavy), materialised view (refresh on alias change).
- ADR-076 Map drawing (REQ-055) — `GET /api/v1/map` returns data only; `static/app.js` draws SVG on a circle layout sorted by name; each line two segments (yellow near caller, green near callee), reverse pairs offset; legend beside — server-side SVG (click still needs script), force layout (moving positions), canvas (not accessible).
- ADR-077 Faulty state (REQ-056, REQ-058) — table `faults(service pk, set_by, set_at)`, current state only; set by team token (`PUT/DELETE /api/v1/services/{service}/fault`), session writer or admin (`/api/v1/admin/services/{service}/fault`, CSRF), CLI (`operator`); `set_by` text `team <name>` / `account <username>` / `operator`; delete idempotent 204 — history table (later, audit).
- ADR-078 Notifications (REQ-057) — computed at read time: red for direct callers, yellow for direct callees; a service with both shows red — stored notifications (duplicated state, stale risk).
- ADR-079 MCP (REQ-059) — `rmcp` 3.12.1 (Apache-2.0, MSRV 1.88), Streamable HTTP, stateless with JSON responses, mounted at `/mcp`; tools `broker_map`, `broker_faults` (open), `set_fault`, `clear_fault` (token in `Authorization` header, never an argument); Origin and Host checks — hand-written JSON-RPC subset (own protocol maintenance), stateful sessions (in-memory state breaks the stateless NFR).
- ADR-080 Maven Central (REQ-060) — Sonatype Central Portal, `central-publishing-maven-plugin` 0.12.0 (Apache-2.0) in profile `central`, CI job on `refs/tags/v*` only, `maven-gpg-plugin` (primary key), sources and javadoc jars, `autoPublish` with `waitUntil` published; developers and scm added to the parent POM — manual publish in the portal (extra step), legacy OSSRH (not the documented path for new namespaces; not verified).
- ADR-081 Example (REQ-061) — `example/producer` and `example/consumer` as separate Maven projects outside the `java/` reactor (no coverage gate on Spring Boot code), pinned to 0.2.0 and updated by `scripts/version.sh`; CI compiles them against installed reactor artefacts — inside the reactor (Spring Boot in the build and coverage).
- ADR-082 Launcher serves HTTPS with a local certificate (REQ-046, REQ-044, REQ-045; user answer Q2 "Local HTTPS" after the warning "browsers show a warning" and the note that it changes the 0.1.0 rule; amends ADR-060 and ADR-064 for the launcher) — the no-command launcher serves HTTPS on its loopback listener (default `127.0.0.1:8080`), TLS 1.3 only, with the settings `[tls]` certificate and key when both are set, else the local certificate of ADR-083; `serve` unchanged (no certificate: plain HTTP on loopback, no generated certificate); the rule now reads "only the launcher generates a certificate, for its own loopback listener" (REQ-044 and REQ-045 wording to align by the product manager) — alternatives: plain loopback HTTP for the launcher (Safari may refuse the `Secure` cookie, sign-in fails there), a certificate installed in the system or browser trust store (changes what the whole account trusts, admin rights on some systems), a certificate from a certificate authority (no public name for loopback), `Secure` cookie off in the launcher (refused by REQ-045) — reason: `Secure` works on any https origin, the browser exception is one click, and the certificate names loopback only and is trusted by nobody but the user's browser after that click. Assumption to verify on a Mac and in Chrome and Firefox at release: Safari keeps a `Secure` cookie of an origin whose certificate the user accepted.
- ADR-083 Local certificate of the launcher (REQ-046, technical; amends ADR-059 HSTS and ADR-071 for the launcher) — module `transport::local_cert` with `rcgen` 0.14.10 (`ring` backend, PEM; a runtime crate from 0.2.0): ECDSA P-256, self-signed end-entity, names `127.0.0.1`, `::1`, `localhost`, validity 365 days (below the 398-day limit of current browsers); files `launcher.crt` and `launcher.key` in a `tls` folder of the per-user configuration folder, key created with mode `0600` on Unix; reused while more than 30 days remain and the names match, else regenerated with a log line naming the path; never added to a trust store; no `Strict-Transport-Security` in launcher responses (browsers ignore it on IP addresses; on `localhost` it would outlive the certificate); the key is never logged, the paths are; TLS 1.3 only and the Host check on — alternatives: a new certificate at each start (a new browser exception each time), memory only (the same), the OS keyring (not portable) — reason: the browser keeps its accepted exception while the certificate is unchanged (assumption, to verify in Chrome, Firefox and Safari at release).
- ADR-084 macOS and Windows executables (Q1 closed; user answer "Plain executable (Recommended)"; amends ADR-066) — one plain executable per platform, no app bundle, no code signing and no notarisation in 0.2.0 (no paid Apple Developer membership, no Windows signing certificate); on macOS a double click opens Terminal where the broker runs (assumption, to verify on a Mac at release); Gatekeeper may refuse an unsigned file downloaded through a browser on first run and SmartScreen may warn on Windows: the release notes give the one-time allow step (to verify on each platform); a signed and notarised `.app` later, when the owner has the membership, with the secrets in CI — alternatives: unsigned `.app` zip (Gatekeeper warning, right-click Open), signed and notarised `.app` (paid membership now) — reason: the user's choice, no extra cost.
- ADR-085 Database visibility (REQ-048; REFINE 6, user decision "anonymous visitors see only whether a database is connected, signed-in users see the details"; amends ADR-067 reason and the 0.2.0 draft of the status route) — the banner on every page and `GET /api/v1/status` show an anonymous visitor only `{"database":{"connected":true|false}}`; host, port, database name, user and the reason of a missing connection only to a signed-in user (session); the password never; `setupRequired` is not in the anonymous view (the set-up page's state comes from the server, TECHNICAL, the Principal Engineer checks the page script) — alternatives: details to everyone (the first draft; exposes the database host to the public), no status for anonymous visitors (the banner would need a session) — reason: the user's decision; a public page must not reveal the database host or name, and yes or no is enough for a visitor.

## Component map

See docs/architecture.md (diagram) and the sub-documents. Rust modules (0.1.0): config, transport (ADR-059 to ADR-062: listener mode, certificate loading, TLS accept loop, HSTS), model, store, auth, account, session, rights, api, definitions, resolve, web, ui, admin, app, error. Java modules: contract-annotations (ADR-035), contract-core (reads JSON/YAML OpenAPI and converts Swagger 2.0), contract-analysis, contract-broker-client, contract-maven-plugin.

0.2.0 additions: Rust modules `launcher`, `settings`, `store::backend`, `map`, `mcp`; `transport::host_check`, `transport::local_cert`; `api` setup, status, map, faults, alias and settings routes; `web` map and set-up pages. Java: `@ContractServiceName` in contract-annotations, alias reading in contract-analysis, `putAlias` in contract-broker-client, alias publication in contract-maven-plugin. Example projects in `example/` (outside the reactor).

## NFR targets

- 0.0.1 targets: See docs/architecture-quality.md § Non-functional targets (not measured).
- 0.1.0 targets (not measured): sign-in p95 under 300 ms on the reference 2-vCPU server; at most 4 concurrent hashes; one indexed query per session check, `last_seen_at` written at most once a minute; image target under 60 MB compressed (assumption); TLS handshake p95 under 20 ms on the reference server (assumption, ECDSA or RSA-2048 certificate); handshake timeout 10 s; at most 1024 open connections; start-up refusal of an unsafe listener before the database is contacted.

## Crates

See docs/architecture-quality.md § Crate and library shortlist (versions, licences, reasons for rejects). 0.1.0 adds `argon2` 0.6.0 (MIT OR Apache-2.0, MSRV 1.85) and, for HTTPS (ADR-059, ADR-061): `tokio-rustls` 0.26.6 (MIT OR Apache-2.0, MSRV 1.71), `rustls` 0.23.46 with features `ring` and `std` only (Apache-2.0 OR ISC OR MIT, MSRV 1.71; TLS 1.2 code present through `sqlx`'s `tls12`, not offered), `ring` 0.17.14 (already in the tree through sqlx, no new C build), `rustls-pki-types` 1.16.0 (MIT OR Apache-2.0, PEM parsing), `hyper-util` 0.1.21 (MIT, features `server-auto`, `tokio`; already in the tree through axum), `rcgen` 0.14.10 (MIT OR Apache-2.0, MSRV 1.88; test-only until 0.2.0, then a runtime crate for the launcher's local certificate, ADR-083, `ring` backend, PEM). Versions as built (testcontainers 0.27.3, swagger-models 2.2.55 transitive, Swagger 1.x reader excluded): ADR-037. Container images: `rust:1-bookworm`, `gcr.io/distroless/cc-debian12:nonroot` (pinned by tag).

## NFR targets 0.2.0 (assumptions, not measured)

- Launcher: browser opened within 3 s without a database, local certificate made or reused within 1 s (assumption); database test 5 s timeout; test+save+connect within 10 s.
- Map read p95 under 300 ms for 500 services and 5,000 calls; map page 500 nodes under 1 s; fault visible on next read.
- Atomic settings save; no background task added. Details: docs/architecture-start.md, docs/architecture-map.md.

## Crates 0.2.0 (added to the shortlist of docs/architecture-quality.md)

- `rmcp` 3.12.1 (Apache-2.0, MSRV 1.88), `open` 5.4.5 (MIT), `toml` 1.2.3 (MIT or Apache-2.0), `directories` 6.0.0 (MIT or Apache-2.0). Maven: `central-publishing-maven-plugin` 0.12.0 (Apache-2.0); gpg, source and javadoc plugins at the latest 3.x (to fix at coding time). MSRV of toml, open and directories checked at coding time (`cargo check` on the local 1.100 toolchain is the floor used by the project).
- Rejected: `webbrowser` 1.2.8 (MIT OR Apache-2.0, equivalent; `open` chosen for the simpler API), hand-written MCP (ADR-079), `keyring` (not portable for the first release), JSON settings file (ADR-069).

## Risks (for future work)

- 0.2.0: Safari cookie on `serve`'s plain loopback and on the launcher's certificate (to verify on a Mac, ADR-082); macOS Gatekeeper and Windows SmartScreen for unsigned executables (ADR-084); Windows console (ADR-066); database password in clear in the settings file (business accepted); fault history absent; `rmcp` dependency count and build time; Maven Central first real publish only at the first tag and versions immutable; example end-to-end run manual; REQ-051 wording to align (ADR-068); Maven 4 not supported by the Central publishing plugin (keep Maven 3.9.x in the release job).

- Shallow constant propagation: some URLs unresolved (ADR-017).
- Spring Boot 4 Jackson 3 packages: assumption, verify on a fixture.
- Plugin dependency clashes with Maven libraries (no shading), now including the Swagger converter.
- Large first version (business risk), batches set at release.
- Rust MSRV 1.100 vs crate MSRV: verify with `cargo check` (PE). Argon2 needs 1.85.
- Swagger 2.0 conversion may change types or names; only fixture tests check it (ADR-030).
- Raw REST callers must convert Swagger 2.0 themselves (ADR-030); broker-side conversion postponed.
- Maven versions with `+` are refused (ADR-032).
- Swagger converter brings the Swagger 2.0 model dependency: check the tree at coding time (possible clash, ADR-030); the build is not recorded as checked for clashes.
- Verify with no fallback (ADR-034): an unusable declared file fails every call to its provider until the file is fixed (by design; the mode can lower it).
- Plugin Java artefacts are not measured against the Maven runtime of user projects (no shading, ADR-037 context).
- 0.1.0: no login rate limit (ADR-058).
- 0.1.0 transport: the session cookie is `Secure` always (ADR-062); Safari may refuse it over plain loopback HTTP of `serve` (verify at release; if so, that plain mode is unusable in Safari, a business decision; the launcher is HTTPS, ADR-082).
- 0.1.0 transport: a certificate renewal needs a restart (ADR-061); no automatic issuance; TLS 1.3 only (ADR-059), so clients without it cannot connect; the TLS 1.2 code in the binary (through sqlx's `tls12`) is inactive by configuration and tested, not removed.
- 0.1.0 transport: a Java client trusts only certificates its JDK trusts: an internal certificate authority must be added to the JDK truststore (a plugin property for a CA file is future work).
- 0.1.0 transport: the key-permission rule (ADR-061) refuses bind-mounted keys with group or other access; some Docker Desktop mounts show other modes: the operator fixes the owner and mode (documented).
- 0.1.0 transport: the initial `admin`/`password` account is open to the first visitor until its password changes (accepted by the user, REQ-038).
- 0.1.0 transport: HSTS (one year, no subdomains) stays in browsers after a switch back to plain HTTP; a switch off TLS needs the browsers' HSTS entry cleared.
- 0.1.0: JavaScript page has no automated test; API tested. Manual browser check at release.
- 0.1.0: GHCR package visibility (assumption: private by default; the owner sets it public once). `latest` moves with each `v*` tag.
- 0.1.0: base images pinned by tag, not digest (roadmap).
- 0.1.0: the business text "REST API stays open" for reads is kept; the administration API is session-protected only (no bearer token).
