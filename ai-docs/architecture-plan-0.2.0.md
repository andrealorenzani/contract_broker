# PLAN 0.2.0 (architect, for the Principal Engineer)

Human docs: docs/architecture-start.md, docs/architecture-map.md, docs/architecture-distribution.md, docs/architecture-transport.md (launcher section). Decisions ADR-064 to ADR-084 in ai-docs/architecture.md. REQ-046 to REQ-061. Target version 0.2.0 (Cargo.toml and POMs already 0.2.0). REFINE 5 applied (user answers Q1 and Q2).

## Answered and open items

- [CLOSED, user answer] Q1 macOS: plain executable, no bundle, Terminal opens; no paid membership now (ADR-084).
- [CLOSED, user answer] Q2 Safari and the cookie: the launcher serves HTTPS with a local certificate; browser warning accepted; the 0.1.0 no-self-signed rule is kept for `serve` and relaxed for the launcher only (ADR-082, ADR-083).
- [TECHNICAL] Database settings take effect at once (ADR-068); REQ-051 says "next start" for all. The product manager aligns REQ-051 (other start-up settings keep "next start").
- [TECHNICAL] `serve` still refuses to start without a database (ADR-067); only the launcher starts without one.
- [TECHNICAL] Windows keeps the console subsystem (ADR-066); unsigned executables (ADR-084).
- [TECHNICAL] The product manager aligns the business wording with ADR-082: REQ-044 (no self-signed certificate: the launcher is the exception), REQ-045 (credentials over HTTPS or loopback; launcher HTTPS), REQ-046 (the browser shows a warning for the local certificate once).
- [TO VERIFY on a Mac or a browser before the release, not a code task] Safari keeps the `Secure` cookie of the accepted launcher origin; Chrome and Firefox keep the exception across restarts while the certificate is unchanged; Finder opens the plain executable in Terminal; Gatekeeper and SmartScreen behaviour for the unsigned executable.

## Components and changes

- `config` (changed): clap definitions only; `Cli.command` becomes optional (none = launcher); all `ServeArgs` values optional, no clap defaults (defaults applied after the file merge); `--settings-file` global; `CONTRACTBROKER_SETTINGS` env. Add `config` subcommands (`show`, `database set|test`).
- `settings` (new): `Settings` struct (serde, TOML `[database]`, `[server]`, `[tls]`), `load(path)`, `save_atomic(path)` (temp in same dir, `sync_all`, rename, mode 0600 on create on Unix), `resolve(cli, file, defaults) -> Effective` with a source per value (`flag`, `environment`, `file`, `default`), `masked_view()`. Path via `directories::ProjectDirs` unless the env var is set. The `tls` folder for the local certificate sits beside `settings.toml`.
- `store::backend` (new): `Backend { current: RwLock<Option<Arc<PgStore>>> }`; implements `Store`, `AdminStore`, `AccountStore`, `Broker`; each method clones the Arc under a read lock then awaits. `connect(options)` builds the PgStore, runs migrations and bootstrap, then swaps under the write lock. `StoreError::NoDatabase` (new variant; error.rs maps it to 503 `no_database`).
- `store::postgres`: `PgStore::connect` takes `PgConnectOptions` (built from fields; `CONTRACTBROKER_DATABASE_URL` parsed with `PgConnectOptions::from_str`); new methods: alias set (advisory lock key constant for the service namespace), `service_calls` replacement inside the clients publication transaction, map read (latest version with clients per service, provider join by name or alias), faults set/clear/list. Latest version order: reuse `latest_endpoints_version`'s order (ADR-008) applied to versions with clients.
- `map` (new, pure): input services (name, alias), edges (caller, provider string, calls), faults (service, set_by, set_at); output `Map { services, calls, notifications }`; self-calls dropped, unmatched providers dropped; notifications red for callers, yellow for callees, red wins in the node view.
- `mcp` (new): `rmcp` 3.12.1 with features for server, Streamable HTTP server transport, macros/schemars as the crate requires (check at coding time, `cargo tree`). Stateless (`stateful_mode` false, `json_response` true). Tools: `broker_map`, `broker_faults`, `set_fault`, `clear_fault`. Token from `Authorization` header (the same auth module function as REST). Mounted at `/mcp` before the no-database check layer (the layer returns 503 `no_database` JSON).
- `transport` (changed): `host_check` middleware in the launcher and plain HTTP modes: Host must equal `listen` or `localhost:<port>` or `[::1]:<port>`; else 403 `forbidden_host`. Not applied in `serve`'s HTTPS mode. No `Strict-Transport-Security` in the launcher.
- `transport::local_cert` (new, ADR-083): `ensure(dir, now) -> (certificate, key)`: `rcgen` 0.14.10 with the `ring` backend and PEM output; ECDSA P-256; self-signed end-entity; SAN `127.0.0.1`, `::1`, `localhost`; validity 365 days; files `launcher.crt` and `launcher.key` in the `tls` folder; key created with mode `0600` on Unix; reused while more than 30 days remain and the names match, else regenerated and a log line names the file. Never called by `serve`, never added to a trust store. Runtime dependency, not dev-only: `rcgen` moves from `[dev-dependencies]` to `[dependencies]` with the features the crate needs (check with `cargo tree`).
- `launcher` (new): `run_launcher(settings, opener, shutdown)`: resolves settings; tries the database (failure -> not connected with reason, logged); chooses the certificate (settings `[tls]` pair when both set, else `transport::local_cert::ensure`); binds `127.0.0.1:8080` (or configured loopback address) with TLS 1.3 only; generates launch token (32 random bytes, `rand`, base64url, prefix `cbl_`); prints and opens `https://127.0.0.1:8080/#setup=<token>` (or `https://127.0.0.1:8080/` when connected); the `Opener` trait has a real implementation (`open` crate) and a test double.
- `api`: add `setup` routes (launch token, unconfigured only: `POST /api/v1/setup/database/test`, `PUT /api/v1/setup/database`), `status` (`GET /api/v1/status`, open), `map` and `faults` reads, alias and fault writes, session fault routes `/api/v1/admin/services/{service}/fault`, admin settings routes (`GET`/`PUT /api/v1/admin/settings`, `PUT /api/v1/admin/settings/database`). The 503 check: all routes except status and setup go through `Backend` which returns `NoDatabase`.
- `web`, `ui`: pages `/setup` (launch token page; redirects to `/config` when connected), `/map`; a database line and a warning banner in every template (context from `status`); `static/app.js` extended: map drawing (SVG via `createElementNS`), fault buttons, settings forms, launch token from `location.hash` (then `history.replaceState` to drop it), header `X-Setup-Token`.
- `admin`: `fault list|set|clear`, `config` commands. Operations go through the store traits; `config` writes the settings file.
- `auth`: reused for alias and fault token checks (scope = team grants).
- `definitions`/`model`: alias validated by the service-name pattern (`model::ServiceName`).

## Migration `0003_map.sql` (sketch)

```sql
ALTER TABLE services ADD COLUMN alias text NULL;
ALTER TABLE services ADD CONSTRAINT services_alias_format CHECK (alias IS NULL OR alias ~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$');
CREATE UNIQUE INDEX services_alias ON services (alias) WHERE alias IS NOT NULL;
CREATE TABLE service_calls (
  service text NOT NULL, version text NOT NULL, provider text NOT NULL,
  calls integer NOT NULL CHECK (calls > 0),
  PRIMARY KEY (service, version, provider),
  FOREIGN KEY (service, version) REFERENCES service_versions (service, version) ON DELETE CASCADE);
CREATE INDEX service_calls_provider ON service_calls (provider);
CREATE TABLE faults (
  service text PRIMARY KEY REFERENCES services (name),
  set_by text NOT NULL,
  set_at timestamptz NOT NULL DEFAULT now());
-- backfill from existing client documents (jsonb_array_elements(clients->'calls'), group by provider, count)
```
Check the exact column and constraint names against migrations 0001/0002 before writing (the `services` pattern and `service_versions` key names).

## Ordered steps (each with tests; the suite runs once at the end, rule 7)

1. Settings: `settings` module, TOML, precedence, atomic save, mode 0600, masked view; `config` clap changes; tests for REQ-051, REQ-052 (tempdir, no DB).
2. Backend switch: `Backend`, `NoDatabase`, 503 mapping, `PgConnectOptions` construction, `serve` still refusing without DB; tests REQ-049 (no DB: every route 503 except status and setup).
3. Launcher: no-command mode, HTTPS on the loopback bind (settings pair or `transport::local_cert`), TLS 1.3 only, no HSTS, Host check, launch token, `Opener` trait, setup routes and page, database line on every page; `rcgen` as a runtime dependency. Tests REQ-046, REQ-047, REQ-048, REQ-044: unreachable DB starts; set-up needs token; Host check; local certificate names are loopback only, key mode `0600`, reused while more than 30 days remain, regenerated near expiry or on a name change; the launcher answers TLS 1.3 and refuses a TLS 1.2-only client; `serve` without a pair never calls `local_cert` (plain HTTP on loopback stays).
4. Set-up save and connect with testcontainers: wrong password refused and nothing saved; right one migrates, bootstraps admin, swaps store; `/api/v1/admin/settings/database` with env override 409 (REQ-047, REQ-051).
5. Admin settings page section and `PUT /api/v1/admin/settings` (validation through start-up checks; env-set values read-only) (REQ-051, REQ-052).
6. CLI parity: `admin fault`, `config show`, `config database set|test` (password from stdin); library tests (REQ-050).
7. Aliases broker side: migration, `PUT .../alias`, conflicts under advisory lock, provider routes by name or alias; tests REQ-053, REQ-054 (Rust side).
8. `service_calls` in clients publication; backfill test; `map` pure function tests; `GET /api/v1/map`, `GET /api/v1/faults`; tests REQ-055, REQ-057.
9. Faults: token routes, session routes with CSRF, persistence across reconnect; tests REQ-056, REQ-058.
10. Map page and drawing in `static/app.js`; legend; page tests (CSP, presence of legend text, script reference) REQ-055, REQ-056.
11. MCP: `rmcp` integration at `/mcp`, four tools, header token, Origin check, stateless; tests REQ-059 (JSON-RPC initialize, tools/list, tools/call with and without token, no-database 503).
12. Java: `ContractServiceName` in `contract-annotations`; analysis reads class-level alias (zero, one, two annotated classes); `BrokerClient.putAlias`; publish sends alias before clients; tests (JUnit) with `// covers: REQ-053`, plus `REQ-054` plugin-side test of provider string passthrough.
13. Example: `example/producer`, `example/consumer` (pinned 0.2.0), README in `example/`; link from README; CI job `example` compiles both against installed reactor artefacts; Rust test reads the workflow for the job (covers REQ-061).
14. Maven Central: parent POM developers and scm, `central` profile (publishing plugin, gpg, sources, javadoc), CI job `maven-central` only on `refs/tags/v*`; Rust test reads `build.yml` for the tag condition (covers REQ-060).
15. `scripts/version.sh`: add `example/**/pom.xml` to the version locations (and check). Note the rule: a new place that shows the version must be added there.

## Tests to write (feature coverage: `// covers: REQ-NNN`)

- REQ-044 `serve` without a certificate pair never makes a certificate; a non-loopback address still refused (regression of 0.1.0 tests).
- REQ-046 launcher starts without a command, serves HTTPS on loopback, opens the opener once (test double); the opened address is `https://127.0.0.1:<port>/`.
- REQ-047 set-up with bad and good settings (testcontainers).
- REQ-048 banner on every page: an anonymous visitor sees yes or no only (pages and status); details and the reason only to a signed-in user (ADR-085).
- REQ-049 no database: 503 on every API and MCP route except status and set-up.
- REQ-050 CLI parity tests (library).
- REQ-051 interface settings: validation, env-shadowed read-only, next-start note.
- REQ-052 file precedence, atomic write, password write-only, file mode.
- REQ-053 alias unique, namespace clash refused both ways, rename frees old alias.
- REQ-054 provider by alias in consumers, resolve and checks.
- REQ-055 map edges, direction, self-calls dropped.
- REQ-056 fault set and clear by page, token and CLI; survives reconnect.
- REQ-057 notifications red and yellow, direct only, end at clear.
- REQ-058 REST routes: token scope, 403 other team, 404 unknown, reads open.
- REQ-059 MCP tools as above.
- REQ-060 workflow file has the central job with the tag condition and the profile (Rust test reading files, like REQ-041/042).
- REQ-061 example folder has both projects and the annotations; README links it.

## NFR and security acceptance

- Map p95 under 300 ms (assumption) on a generated set of 500 services and 5,000 calls, measured only if the PE has a PostgreSQL; otherwise noted as not measured.
- No secret in any response, log or page: test grep over responses (password, token, launch token outside the fragment, key file content).
- Launch token required on set-up routes (403 `setup_token_invalid` without it).
- Atomic save: failure in the rename leaves the old file (test with an injected failure or a read-only directory).
- Local certificate: loopback names only; key mode `0600`; the code path has no trust-store write (review at VERIFY); the launcher sends no HSTS.

## Risks for later (for Future work)

- Safari and Chrome/Firefox behaviour with the launcher's certificate and the `Secure` cookie (to verify on a Mac and in browsers before the release, ADR-082, ADR-083); Safari with `serve`'s plain loopback.
- macOS: Finder opening a plain executable in Terminal, and Gatekeeper refusing the unsigned download (to verify, ADR-084); Windows SmartScreen; Windows console (ADR-066).
- Database password in clear on disk (OS keyring later).
- Fault history and audit: current state only.
- Map layout for thousands of services not targeted.
- Maven Central: first real publish only at the first tag; versions immutable.
- `rmcp` transitive dependency count: check `cargo tree` and build time.
- REQ-051, REQ-044, REQ-045 and REQ-046 wording to align by the product manager (see TECHNICAL items above).
- Example end-to-end run is manual.

## Status

- PLAN 0.2.0 written; REFINE 5 applied (Q1 and Q2 answered, ADR-082 to ADR-084). No question open for the user. Implementation pending.
