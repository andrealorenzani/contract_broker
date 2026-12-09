# Architecture plan 1.1.0 (owner: architect; PLAN done, decisions ADR-202 to ADR-220 in `ai-docs/architecture-adr.md`)

Business scope: `docs/business.md` § Scope of 1.1.0 (planned) and the (planned) REQs in `docs/business-ui.md` (REQ-078, REQ-168, REQ-171), `docs/business-map.md` (REQ-167, REQ-169, REQ-170), `docs/business-hardening.md` (REQ-088, REQ-108, REQ-173, REQ-175, REQ-179), `docs/business-storage.md` (REQ-174, REQ-178), `docs/business-distribution.md` (REQ-176), `docs/business-broker.md` (REQ-177), `docs/business-page.md` (REQ-180), `docs/business-camel.md` (REQ-181).
Human design: `docs/architecture-ui.md` (interface), `docs/architecture-hardening.md`, `docs/architecture-storage.md`, `docs/architecture-distribution.md`, `docs/architecture-quality.md`, `docs/architecture-page.md`, `docs/architecture-camel.md`.

## Batches (the engineer is told one batch, or two small ones, per call)

Principle: UI first; each batch compiles and keeps its own tests; the Principal Engineer runs the full suite once after the last batch (AGENTS rule 7). Batch 1 has four sub-batches because it is the largest; they are done in this order.

### Batch 1.1 — fault details, backend (REQ-169; ADR-208, ADR-209)
1. `src/store/map.rs`: `FaultDetails { description: String, severity: Severity }` (new, in `store/map.rs` or `model.rs`); `set_fault(service, actor, &FaultDetails)`; `declare_outage` passes `FaultDetails::default()` (HIGH, empty).
2. `src/map.rs`: `Fault` gains `description: String` and `severity: Severity` (serde camelCase, so `description`, `severity`, `setBy`, `setAt`).
3. Migrations: `migrations/postgres`, `migrations/mysql`, `migrations/sqlite` get one new file each (next number after `0006_archive`, per engine): `ALTER TABLE faults ADD COLUMN description ...  DEFAULT ''` and `severity ... DEFAULT 'HIGH'`. `src/store/postgres/map.rs`, `src/store/sql_common.rs` (MySQL and SQLite share it), `src/store/sqlite.rs` (`UPSERT_FAULT`): read and write the two columns.
4. KV engines (`src/store/kv/mod.rs`, record of `faults/<service>`): the record gets the two fields with serde defaults (`#[serde(default)]`, severity default HIGH); no schema change for Cassandra or DynamoDB (generic values); memory and Redis share it.
5. `src/api/map.rs`: `change_fault` takes the optional body (`Option<FaultBody>`, 4 KiB limit, `OUTAGE_LIMIT`-style); validation in one pure function `fault_details(body) -> Result<FaultDetails, ApiError>`: description at most 500 Unicode scalar values, no control characters except newline and tab; severity one of `WARNING`, `HIGH`, `CRITICAL` (missing = `HIGH`); invalid = existing 422 validation error. Routes: `PUT /api/v1/services/{s}/fault` (team token), `PUT /api/v1/admin/services/{s}/fault` (session writer or admin, CSRF). Clear removes both fields.
6. `src/mcp.rs`: `set_fault` tool gets optional `description` and `severity` arguments, same validation.
7. `src/admin.rs` (`admin fault set`): optional `--description` and `--severity` flags.
8. Tests (with the code, `// covers: REQ-169`): fault set without severity stored as HIGH; 501-character description refused (500 accepted); control character refused; API returns description and severity in `/api/v1/map` and `/api/v1/faults`; survives a restart on each engine's conformance test (`tests/store_conformance`, memory and SQLite always; the others when their test service is available, as today); clear removes both.
Done when: the REST, MCP and CLI paths store and return both fields; no UI change yet.

### Batch 1.2 — layout, menus, icons, themes, configuration areas (REQ-078, REQ-171; ADR-204 to ADR-207)
1. `src/ui.rs` routes: `/config` redirects (303) to the first area the role allows (or shows "Your role has nothing to configure."); `/config/{area}` for `teams`, `users`, `running`, `database`, `startup`, `certificates`; a forbidden area answers 403 with the page message. `/history` redirects to `/history/outages`; new `/history/outages` and `/history/broken` (REQ-069, REQ-070). `/teams` and `/teams/{team}` stay (`src/web.rs`) and gain the side menu.
2. Templates: `templates/base.html` (top menu with `aria-current`, the SVG icon sprite inside the page, one `<main>` with an optional side menu slot); `templates/side_menu.html` (partial: list of areas, the current one marked); `templates/config.html` split into one template per area (`config_<area>.html`) extending base; no `<h1>Configuration</h1>` anywhere; the area's h1 is the area name.
3. Scripts: `static/app.js` keeps shared helpers only (CSRF, JSON fetch, message line, `textContent` helpers); `static/config.js` (configuration areas), `static/account` code stays in app or moves to `static/account.js`, `static/map.js` (1.4). Each page's `head` block loads only its script. Routes for each script in `src/ui.rs` (`asset()`); the test `the_script_calls_every_configuration_route` is updated.
4. `static/style.css`: CSS custom properties; light palette default, dark under `@media (prefers-color-scheme: dark)`; `color-scheme: light dark`; layout grid with the side menu (220 px) that becomes a horizontal strip below 720 px; tables in `div.scroll` (overflow-x auto); buttons and inputs at least 32 px high; visible focus ring; no inline `style` attributes or `<style>` elements (CSP `style-src 'self'`).
5. Icons: `<symbol>` sprite in `base.html`: `i-check`, `i-cross`, `i-warn`, `i-alert`, `i-map`, `i-api`, `i-history`, `i-config`, `i-team`, `i-user`, `i-gear`, `i-db`, `i-power`, `i-cert`, `i-link`; used as `<svg class="icon" aria-hidden="true"><use href="#i-check"/></svg>`, always next to a text label.
6. Tests: `tests/browser/pages.spec.js` and `splash.spec.js` updated for the new routes; Rust tests in `src/ui.rs` for each area's page: only that area's content, no `Configuration` heading, 403 for a forbidden area, redirect of `/config` for each role (REQ-040 kept).
Done when: every top-menu entry opens its own page; multi-area entries show the side menu; the configuration sections work through the same JSON API as before.

### Batch 1.3 — OpenAPI reference (REQ-167; ADR-203, ADR-211)
1. Route `GET /api/reference?service=&version=` (`src/ui.rs`), page template `templates/reference.html`, script `static/reference.js` (the only new script of this batch). The page reads `GET /api/v1/services/{service}/versions/{version}/endpoints` (same access as today; no new API route). Version defaults to the latest.
2. `static/reference.js` builds the DOM with `createElement` and `textContent` only (no `innerHTML`, no Markdown rendering). Shape: header (title, version, OpenAPI version, info description as plain text); operations grouped by tag (an operation without tag in `default`); each operation is a `<details>` with a summary (method text badge, path, summary); expanded: description, parameters table (name, location, required, type), request body (content types, schema tree), responses (code, description, schema tree). Schema tree: local `$ref` only (`#/components/...`), depth limit 8, cycle shown as "see <Name>", `allOf`/`oneOf`/`anyOf` listed, `enum` shown; an external reference is shown as text and never fetched.
3. No URL literal in `static/reference.js` or `templates/reference.html` other than the broker's own paths (test greps the two files for `http://` and `https://`).
4. `templates/api.html`: each row links to the reference page; the full-document link (REQ-076) stays.
5. Tests: a document with two tags and a nested `$ref` renders every operation and schema (a Rust test of the page's embedded data plus a browser spec case); the no-address test above.
Done when: REQ-167 accepted; no external request on the page (browser spec checks no request leaves the origin).

### Batch 1.4 — service page and map fault controls (REQ-168, REQ-170; ADR-210)
1. `templates/service.html` and `src/web.rs` `service_page`: order: header (name, team, alias, latest version, graphic status: faulty badge with severity text and icon, red and yellow notification counts); link tiles (map filtered to the service, API reference or API page filtered to it, outage and broken-contract history, team); fault area (current state, severity dropdown WARNING/HIGH/CRITICAL defaulted to HIGH, description textarea max 500 with counter, buttons "Mark as faulty", "Clear fault"); verification area (one row per check: icon, text status `passed`/`failed`/`warning`, check, consumer, provider, call, counterpart version, message); then the existing versions, deployments, who-calls and what-it-calls tables, with every service name a link to its page (callees are not links today).
2. `static/service.js`: fault form (session writer or admin; readers see the state and no form; the broker enforces it, REQ-040) calls `PUT`/`DELETE /api/v1/admin/services/{s}/fault`.
3. `static/map.js` (moved from `app.js`): side panel shows the description in full and the severity; its fault form has the same severity dropdown (default HIGH) and description field; a node carries a severity badge (text, not colour alone); notifications keep their colours (REQ-057).
4. Tests: page data test finds the four link tiles; every verification row has an icon and a text status; the map data for a faulty service carries description and severity; the browser spec sets a fault with the default severity and reads HIGH back.
Done when: REQ-168 and REQ-170 accepted; Batch 1 complete (REQ-078, REQ-167 to REQ-171).

### Batch 2 — security checks (REQ-088, REQ-108, REQ-173, REQ-174, REQ-175, REQ-179; ADR-213 to ADR-216)
2.1 (CI and deny): `deny.toml` `[advisories] yanked = "deny"` (ADR-216); verify `Cargo.lock` has no yanked crate (the `cargo deny` job does it); check `.github/workflows/build.yml`: the jobs `workflow-lint` (actionlint, present) and `advisories` (cargo-deny, OSV, Java licences, present) must be in the `needs` of the `build` and `release` jobs, add them if not; REQ-088 wording ("any severity") kept by `vulnerability = deny` (default).
2.2 (code): REQ-174 in `src/settings/database.rs`: a DynamoDB endpoint that is not loopback and not `http` refused unless `allow_unencrypted` (REQ-071), checked at set-up and at start-up; REQ-175: the `/mcp` route uses the `transport/hosts.rs` `accepts()` check of the HTTPS listener, refused with the same answer as the other routes; REQ-179: aws-config and aws-sdk-dynamodb without the default HTTPS client, the SDK HTTP client on rustls with `ring` (verify the feature name of `aws-smithy-http-client` with `cargo tree`; the tree must show one provider, `ring`).
Tests: refused plain non-loopback DynamoDB endpoint; accepted with opt-out and for loopback; MCP with listed and unlisted Host; `cargo tree` check as a test or a CI step (`scripts/` check, ADR-215).
Fallback for REQ-179: if the SDK cannot use `ring` without a fork, the batch stops that item and reports it in `## Future work` (no owner question needed: the requirement is kept, the item moves to the roadmap).

### Batch 3 — examples over HTTPS (REQ-176; ADR-217)
`example/*/pom.xml` (4 POMs) `brokerUrl` to `https://127.0.0.1:8443` (the broker's default HTTPS address); no `caCertificate` in the POM: trust comes from the environment variable `CONTRACTBROKER_CA_CERTIFICATE` (plugin default, REQ-154) or the JDK store; `example/README.md` and `README.md` steps; `scripts/example-run.sh` URLs. Test: reads the example POMs and finds no `http://` broker address (the example services' own `booking.url` are not broker addresses).

### Batch 4 — build and delivery (REQ-177, REQ-178, REQ-180; ADR-212, ADR-218, ADR-219)
4.1: REQ-177 is already in place (`.dockerignore` keeps `assets/images/splash_screen.png`, `docs/changelog.md`, `releases/*/RELEASE_NOTES.md`; Dockerfile copies them): add the test that reads both files and finds each path. REQ-180: `scripts/page-data.py` (Python 3 standard library only: `tomllib`, `xml.etree.ElementTree`) writes the library table and the timeline between the markers `<!-- generated:libraries -->` and `<!-- generated:timeline -->` of `github_page/index.html` (the page keeps no script, ADR-152); test: the marked blocks equal the script output and no other version string is typed in the page source.
4.2: REQ-178 engine features: `Cargo.toml` `[features]` `default = ["postgres", "mysql", "sqlite", "cassandra", "dynamodb", "redis"]`; each engine's module (`src/store/postgres`, `mysql`, `sqlite`, `kv/cassandra`, `kv/dynamodb`, `kv/redis`) and its optional dependencies behind `cfg(feature)`; `memory` always compiled; the set-up page's engine list (`templates/config_database.html`) and the settings validation only list compiled engines; a settings file naming a missing engine stops with a message. CI: one extra job builds `--no-default-features --features sqlite` (and `cargo check` of each single engine). Test: compile check of one engine; a test that the default feature set lists every engine.

### Batch 5 — verification (REQ-181; ADR-220)
Extend `java/contract-analysis` response-type recording (`clients/HttpClient5Model.java`, `clients/CamelModel.java`, `clients/ClientTypes.java`) so the response type and fields of Apache HttpClient 5, `camel-http` and `camel-ahc` are recorded like the other libraries. Test: a fixture with a response field removed from the published document fails the `verify` goal for each of the three libraries (`java/contract-maven-plugin` integration test or `contract-analysis` unit test, as the existing ones do).

### Batch 6 — quality (no requirement; ADR-218)
1. The account test on the first sign-in password change and the Cassandra concurrent-replacement conformance test (`tests/store_conformance`, `src/store/kv/tests.rs` line with `Racing`): remove timing assumptions (fixed number of rounds, joins and barriers instead of sleeps); roadmap item "Flaky Cassandra conformance test" closed.
2. Aggregate JaCoCo: new Maven module `java/contract-coverage` (packaging `pom`, not published: `maven.deploy.skip` true, `report-aggregate` goal of `jacoco-maven-plugin` over all other modules); `scripts/java-coverage.sh` reads `java/contract-coverage/target/site/jacoco-aggregate/jacoco.xml`. The 85% gate stays; if the true figure is below it, tests are added, never the gate lowered (AGENTS rule 7b).

## Crates (1.1.0)

No new runtime crate. Changed: `aws-config` and `aws-sdk-dynamodb` features (REQ-179, default HTTPS client removed; `aws-smithy-http-client` with its `ring` feature, to verify). No new Java dependency (JaCoCo `report-aggregate` is part of the existing `jacoco-maven-plugin`, version as in `java/pom.xml`). Python script of REQ-180 uses the standard library only.
Not chosen: swagger-ui-dist (ADR-203). Licences: unchanged set (`deny.toml` allow list).

## Non-functional targets (1.1.0, assumptions; measured where a tool exists)

- Security: CSP unchanged (`default-src 'none'; script-src 'self'; style-src 'self'`); no inline script or style; every page opens with no request outside the broker origin (REQ-167, browser spec).
- Size: static assets added in 1.1.0 at most 120 KB source in total (assumption); binary growth measured with `scripts/measure.sh` at the release, target at most 150 KB over 1.0.1.
- Speed: reference page renders 300 operations and 500 schemas in under 1 s in a current browser (assumption, checked in the browser spec when Firefox is available); service page and map unchanged (p95 targets of 0.6.1 still hold: `docs/architecture-measures.md`).
- Accessibility: contrast at least 4.5:1 in both themes; every control keyboard reachable; status never by colour alone; usable at 320 px width.
- Reliability: the fault change is one transaction on SQL engines and one atomic write on key-value engines (as today); no migration rewrites data (DEFAULT values only).

## Risks

- Owner expects the real Swagger UI look: ADR-203 gives Swagger-style rendering; if the owner wants the bundle, a later version adds swagger-ui-dist with its size and CSP cost (REQ-167 unchanged).
- REQ-179 may not be reachable with the SDK's current feature set: fallback in Batch 2.2 (reported, not blocking).
- REQ-178 feature combinations: each single-engine build must compile; the CI job protects it.
- Java coverage may fall when the aggregate report is true (Batch 6); tests are to be added.
- The app.js split (Batch 1.2) can break the browser specs: they run in CI (Firefox job) and are updated in the same batch.
- Migration numbering per engine: the next free number is taken at implementation time (the plan does not fix it).

## Ordered implementation (summary)

1. Batch 1.1, 1.2, 1.3, 1.4 (UI; 1.1 first because 1.4 reads the new fields).
2. Batch 2.1, 2.2. 3. Batch 3. 4. Batch 4.1, 4.2. 5. Batch 5. 6. Batch 6.
After the last batch: the Principal Engineer runs the quality suite once; the Documenter runs; then the architect verifies the module architecture at release.
