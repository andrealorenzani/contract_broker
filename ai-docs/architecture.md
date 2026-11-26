# Architecture notes (AI)

## Index of human docs (managed)

- docs/architecture.md § Architecture — L1-9 (9 lines)
- docs/architecture.md § Component map — L10-27 (18 lines)
- docs/architecture.md § Sub-documents — L28-38 (11 lines)
- docs/architecture.md § Main technical decisions — L39-53 (15 lines)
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
- docs/architecture-broker.md § Components — L5-24 (20 lines)
- docs/architecture-broker.md § Data flow of a write — L25-32 (8 lines)
- docs/architecture-broker.md § Data model (PostgreSQL, migrations embedded in the binary) — L33-46 (14 lines)
- docs/architecture-broker.md § REST API (JSON, base path `/api/v1`) — L47-69 (23 lines)
- docs/architecture-broker.md § Web pages (REQ-007) — L70-73 (4 lines)
- docs/architecture-broker.md § Administration (command line, kept) — L74-81 (8 lines)
- docs/architecture-broker.md § Non-functional points of the broker — L82-90 (9 lines)
- docs/architecture-broker.md § Decisions — L91-103 (13 lines)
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
- docs/architecture-plugin.md § Risks and limits (for the roadmap) — L82-87 (6 lines)
- docs/architecture-quality.md § Architecture: quality and dependencies — L1-2 (2 lines)
- docs/architecture-quality.md § Non-functional targets (0.0.1) — L3-19 (17 lines)
- docs/architecture-quality.md § Testing approach — L20-26 (7 lines)
- docs/architecture-quality.md § Continuous integration — L27-30 (4 lines)
- docs/architecture-quality.md § Crate and library shortlist — L31-81 (51 lines)
- docs/architecture-quality.md § MSRV and toolchain — L82-85 (4 lines)
- docs/architecture-security.md § Architecture: security — L1-2 (2 lines)
- docs/architecture-security.md § Assets — L3-11 (9 lines)
- docs/architecture-security.md § Threat model (summary, STRIDE) — L12-40 (29 lines)
- docs/architecture-security.md § Controls in detail — L41-54 (14 lines)
- docs/architecture-security.md § Supply chain — L55-61 (7 lines)
- docs/architecture-security.md § Residual risks — L62-70 (9 lines)
- docs/architecture-transport.md § Architecture: transport and TLS (0.1.0) — L1-4 (4 lines)
- docs/architecture-transport.md § Two modes, one listener — L5-19 (15 lines)
- docs/architecture-transport.md § Certificate and key — L20-28 (9 lines)
- docs/architecture-transport.md § TLS settings — L29-37 (9 lines)
- docs/architecture-transport.md § Session cookie and credentials — L38-43 (6 lines)
- docs/architecture-transport.md § Plugin — L44-48 (5 lines)
- docs/architecture-transport.md § Container — L49-53 (5 lines)
- docs/architecture-transport.md § Start-up order — L54-60 (7 lines)
- docs/architecture-transport.md § Components (Rust, module `transport`) — L61-71 (11 lines)
- docs/architecture-transport.md § Decisions — L72-81 (10 lines)
- docs/architecture-transport.md § Tests — L82-89 (8 lines)
- docs/architecture-transport.md § Known limitations — L90-95 (6 lines)

Refresh with `scripts/doc-index.sh <files>` after any change of a managed doc.

## Sub-documents (ai-docs)

- ai-docs/architecture-plan-0.1.0.md — PLAN 0.1.0: components, data model DDL, store operations, ordered steps for the Principal Engineer, test plan, NFR targets, risks (0.1.0 built; REFINE 4 list at its top).
- docs/architecture-transport.md (0.1.0, human) — HTTPS mode, plain loopback mode, certificate inputs, start-up checks, cookie and headers; indexed in docs/architecture.md.
- ai-docs/architecture-plan-0.0.1.md — ordered implementation steps for the Principal Engineer, with the tests and the REQ ids of each step, Swagger and external-file steps included (PLAN 0.0.1, REFINE 1; archived in the release snapshot after release).

## Status

- 0.0.1: PLAN done, REFINE 1 done (ADR-030 to ADR-033), REFINE 2 done (ADR-034; deviations ADR-035 to ADR-040). Implemented and released (state in ai-docs/code.md).
- 0.1.0: PLAN done (REQ-033 to REQ-045, REQ-007, REQ-015 and REQ-030 rewritten). REFINE 2 (user answer on HTTPS) and REFINE 3 (user decisions: initial `admin`/`password` kept, plain HTTP on loopback only without certificate, no self-signed, plugin opt-in kept) applied. Decisions ADR-041 to ADR-063. No question open. Implemented (state in ai-docs/code.md). REFINE 4 (user accepted the engineer's deviations): ADR-044, ADR-059, ADR-063 amended, human docs updated.

## Open questions

- none (Q1 answered by the user: "The broker should be 100% secure, make it serving https if needed"; applied as ADR-059 to ADR-062).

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
- Dependencies: new Rust crates `argon2` 0.6.0 (ADR-042), `tokio-rustls` 0.26.6, `rustls` 0.23.46 (ring, TLS 1.3 only), `rustls-pki-types` 1.16.0, `hyper-util` 0.1.21 (ADR-059), and `rcgen` 0.14.10 as a test-only crate; no cookie crate, no `subtle` (ADR-044).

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
- ADR-059 HTTPS served by the broker (REQ-043, REQ-045; user answer Q1, "The broker should be 100% secure, make it serving https if needed") — with a certificate and key the broker serves HTTPS itself on its one listener, TLS 1.3 only, through `tokio-rustls` 0.26.6 and `rustls` 0.23.46 with the `ring` provider; accept loop on `hyper-util` 0.1.21 (`server-auto`), handshake timeout 10 s, at most 1024 open connections, graceful stop on SIGINT or SIGTERM, `Strict-Transport-Security: max-age=31536000` in HTTPS mode only — alternatives: a reverse proxy in front (the first plan's default, refused by the user: the broker must be secure on its own); `axum-server` (the same TLS library behind an extra layer; the accept loop, its timeouts and limits are not ours); `native-tls` or OpenSSL (a C library per platform, more dependencies); TLS 1.2 and 1.3 (more code and configurations for clients this project does not need, JDK 17 and current browsers speak 1.3) — reason: one process, one listener and one protocol keep the rule of REQ-043 checkable; TLS 1.3 only is the strictest set the project's clients support; consequence: a client without TLS 1.3 cannot connect (future work if asked). Amended at 0.1.0 implementation: the `rustls` build contains TLS 1.2 code because `sqlx` enables its `tls12` feature (not removable without dropping that feature); the server configuration offers TLS 1.3 only and a test checks a TLS 1.2-only client is refused. HTTP/1.1 only (no HTTP/2), with a 30 s header read timeout that also covers idle kept-alive connections (closes the earlier limitation).
- ADR-060 Plain HTTP only on a loopback address (REQ-044, REQ-045; user decision "HTTP on localhost only" without a certificate) — without a certificate and key the broker listens in plain HTTP only when `CONTRACTBROKER_LISTEN` is a numeric loopback address (`127.0.0.0/8` or `::1`); any other address stops the start-up, before the database is contacted; the check parses the address (no DNS: `localhost` is refused with a message to use `127.0.0.1`); one listener, so no network request reaches a plain listener; no self-signed certificate is generated and no option turns the rule off (REQ-044) — alternatives: a start-up warning and sign-in allowed over plain HTTP (refused by the user, it sends passwords in clear); sign-in refused unless a setting says TLS is in front (refused: a remote plain listener must not exist at all); a per-request peer check (redundant with the bind).
- ADR-061 Certificate and key inputs (REQ-043, REQ-044; technical; amends ADR-054 for the container) — PEM files named by `CONTRACTBROKER_TLS_CERT` (certificate chain, leaf first) and `CONTRACTBROKER_TLS_KEY` (PKCS#8, PKCS#1 or SEC1), both or neither, read once at start-up with `rustls-pki-types` 1.16.0 (PEM parsing); the key must not be readable by group or others on Unix (refused otherwise, message gives the `chmod` fix); the key content is never logged, the file paths are; a key that does not match the certificate, an unreadable or invalid file stops the start-up; no reload, renewal means a restart; the container reads `tls.crt` and `tls.key` from the mounted directory `/run/contract-broker/tls`, the key owned by UID 65532 (the distroless `nonroot` user) — alternatives: key content in environment variables (visible to the process environment and host tools, large values); PKCS#12 (a password in the configuration, more parsing); a file watcher for hot reload (more states; restart is the accepted renewal path); the files are the standard form of certificates from any certificate authority.
- ADR-062 Session cookie always `Secure` (REQ-045; amends ADR-043; supersedes the 0.1.0 setting `CONTRACTBROKER_SECURE_COOKIES`, removed) — `cb_session` carries `Secure` in every mode, so no deployment can send it without the flag — alternative: a setting that turns the flag on (the first plan's option, refused by the business rule); `Secure` only on HTTPS (the plain loopback mode would then store cookies without the flag) — consequence (assumption to verify at release): current Chrome and Firefox accept `Secure` cookies on `http://localhost` and `http://127.0.0.1`; Safari may not, so sign-in in the plain loopback mode may fail there; HSTS is sent only in HTTPS mode (ADR-059).
- ADR-063 Account and session refinements at 0.1.0 implementation (technical; user accepted the engineer's deviations, REFINE 4) — (a) a new password must differ from the current one (422 `invalid`); (b) usernames, like every name, start with a letter or digit (`model::is_valid`, the reason is the `.`/`..` path segments); (c) disabling an account deletes its sessions at once (not on the next request); (d) data pages (`/`, `/services/{service}`) redirect an account that must change its password to `/config` (303) and send `no-store`; (e) the stylesheet moved from `/style.css` to `/static/style.css`; (f) `app::run` takes the input reader so `admin user set-password` is tested without a process. Reasons: the engineer's deviations, accepted by the user; (b) also matches the `.`/`..` path-segment reason in `model::is_valid`; (c) is the consequence of "a disabled user loses access at once" (REQ-035).

## Component map

See docs/architecture.md (diagram) and the sub-documents. Rust modules (0.1.0): config, transport (ADR-059 to ADR-062: listener mode, certificate loading, TLS accept loop, HSTS), model, store, auth, account, session, rights, api, definitions, resolve, web, ui, admin, app, error. Java modules: contract-annotations (ADR-035), contract-core (reads JSON/YAML OpenAPI and converts Swagger 2.0), contract-analysis, contract-broker-client, contract-maven-plugin.

## NFR targets

- 0.0.1 targets: See docs/architecture-quality.md § Non-functional targets (not measured).
- 0.1.0 targets (not measured): sign-in p95 under 300 ms on the reference 2-vCPU server; at most 4 concurrent hashes; one indexed query per session check, `last_seen_at` written at most once a minute; image target under 60 MB compressed (assumption); TLS handshake p95 under 20 ms on the reference server (assumption, ECDSA or RSA-2048 certificate); handshake timeout 10 s; at most 1024 open connections; start-up refusal of an unsafe listener before the database is contacted.

## Crates

See docs/architecture-quality.md § Crate and library shortlist (versions, licences, reasons for rejects). 0.1.0 adds `argon2` 0.6.0 (MIT OR Apache-2.0, MSRV 1.85) and, for HTTPS (ADR-059, ADR-061): `tokio-rustls` 0.26.6 (MIT OR Apache-2.0, MSRV 1.71), `rustls` 0.23.46 with features `ring` and `std` only (Apache-2.0 OR ISC OR MIT, MSRV 1.71; TLS 1.2 code present through `sqlx`'s `tls12`, not offered), `ring` 0.17.14 (already in the tree through sqlx, no new C build), `rustls-pki-types` 1.16.0 (MIT OR Apache-2.0, PEM parsing), `hyper-util` 0.1.21 (MIT, features `server-auto`, `tokio`; already in the tree through axum), test-only `rcgen` 0.14.10 (MIT OR Apache-2.0, MSRV 1.88, generates test certificates, never the broker). Versions as built (testcontainers 0.27.3, swagger-models 2.2.55 transitive, Swagger 1.x reader excluded): ADR-037. Container images: `rust:1-bookworm`, `gcr.io/distroless/cc-debian12:nonroot` (pinned by tag).

## Risks (for future work)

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
- 0.1.0 transport: the session cookie is `Secure` always (ADR-062); Safari may refuse it over plain loopback HTTP (verify at release; if so, the plain mode is unusable in Safari, a business decision).
- 0.1.0 transport: a certificate renewal needs a restart (ADR-061); no automatic issuance; TLS 1.3 only (ADR-059), so clients without it cannot connect; the TLS 1.2 code in the binary (through sqlx's `tls12`) is inactive by configuration and tested, not removed.
- 0.1.0 transport: a Java client trusts only certificates its JDK trusts: an internal certificate authority must be added to the JDK truststore (a plugin property for a CA file is future work).
- 0.1.0 transport: the key-permission rule (ADR-061) refuses bind-mounted keys with group or other access; some Docker Desktop mounts show other modes: the operator fixes the owner and mode (documented).
- 0.1.0 transport: the initial `admin`/`password` account is open to the first visitor until its password changes (accepted by the user, REQ-038).
- 0.1.0 transport: HSTS (one year, no subdomains) stays in browsers after a switch back to plain HTTP; a switch off TLS needs the browsers' HSTS entry cleared.
- 0.1.0: JavaScript page has no automated test; API tested. Manual browser check at release.
- 0.1.0: GHCR package visibility (assumption: private by default; the owner sets it public once). `latest` moves with each `v*` tag.
- 0.1.0: base images pinned by tag, not digest (roadmap).
- 0.1.0: the business text "REST API stays open" for reads is kept; the administration API is session-protected only (no bearer token).
