# Architecture plan 1.2.0 (owner: architect; PLAN and REFINE done, decisions ADR-221 to ADR-237 in `ai-docs/architecture-adr.md`)

Scope: REQ-182 to REQ-193 (`docs/business-ui.md`, `docs/business-map.md`, `docs/business-verification.md`, `docs/business-history.md`, `docs/business-broker.md`). Owner's answers (REFINE): Q1 the imported file becomes the service's endpoint definition in the chosen version (publish path); Q2 writers of the owning team and administrators; Q3 the broker converts Swagger 2.0 itself with the plugin's rules; Q4 the latest run of a pair is deleted too when it meets a retention rule (the consumer drops out of the badge until its next run). Human docs: `docs/architecture-service-page.md`, `docs/architecture-retention.md`, `docs/architecture-paging.md`, `docs/architecture-external.md`.

## Components touched

| Component | Change | Requirements |
|---|---|---|
| `store` (trait `Store`, new `RetentionStore`; SQL engines and `store/kv`) | `services`, `versions`, `deployments`, `verifications` take an optional page; `runs_page` (rows and total); `badge_pairs`; `add_run` also writes the summary; retention read, write and prune (summary rows pruned with their runs); `publish` takes a `Publisher` (token or account) | REQ-182, REQ-185, REQ-189, REQ-190, REQ-191, REQ-193 |
| `migrations/{postgres 0010-0011, mysql 0007-0008, sqlite 0007-0008}` | 0010/0007/0007: `verification_latest` (summary per consumer and provider, backfilled) and `retention` (one row); 0011/0008/0008: publisher `account_id` next to `token_id` | REQ-182, REQ-189, REQ-193 |
| `verification` (new, pure) | the test badge rule and the pair rules | REQ-182 |
| `retention` (new) | policy, the periodic pass, the batches | REQ-189, REQ-190 |
| `paging` (new, pure, in `api`) | `page`/`size` parsing, the cap of 500, the total header | REQ-191, REQ-192 |
| `swagger` (new, pure, `src/swagger.rs`) | Swagger 2.0 to OpenAPI 3 with the plugin's rules and notes (ADR-236) | REQ-193 |
| `document` (new, pure, in `api/import.rs` or `src/document.rs`) | JSON or YAML text to `serde_json::Value` with the limits (ADR-237) | REQ-193 |
| `api` (`api/admin.rs`, `api/import.rs` new) | paged lists, retention routes, the import route (session, writer of the owning team or administrator) | REQ-189, REQ-191, REQ-192, REQ-193 |
| `rights` / `auth` | a session check "writer of the owning team or administrator" for the import (the bearer `authorize` stays for the token routes) | REQ-193 |
| `web/service.rs`, `web.rs`, templates | the header badge, the `details` sections, the runs page `/services/{service}/runs` | REQ-182 to REQ-186 |
| `static/service.js`, `static/config.js`, `static/api.js` | fault form inside its section; paged config lists; `Add external API` button and file queue | REQ-183, REQ-192, REQ-193 |
| API reference template and `static/reference.js` | four buttons in the service section | REQ-187 |
| `java/contract-runner` (shared by the Maven and Gradle plugins) and `java/contract-maven-plugin` | undeclared providers listed, not failed; folder of definitions | REQ-188 |
| `java/contract-core` (`OpenApiReader`) and fixtures `tests/fixtures/swagger2/` | the reference of the converter rules; the Java test on the shared fixtures | REQ-193 |

## Batches (one batch per engineer call; the full suite runs once, after the last documentation step)

1. Paging and store contract (REQ-191, REQ-192): `paging` module, paged REST lists with `X-Total-Count`, paged admin lists, the store signatures. Tests first on the memory and PostgreSQL engines.
2. Verification summary and retention (REQ-182 data, REQ-189, REQ-190): migrations 0010/0007/0007, `add_run` writes the summary, `badge_pairs`, `RetentionStore`, the pass (summary rows pruned with their runs, ADR-222), the `/config/retention` area and its route. Tests per engine (conformance suite) and on the pruning rules.
3. Service page (REQ-182 to REQ-186): header badge, five-run section with `details` rows, `See all` runs page, expandable fault section, version and callers section. Tests on the page data (the states, the order, the counts).
4. API reference buttons (REQ-187): template buttons (ADR-234). Independent of the import.
5. Plugin bulk declaration (REQ-188): verify flow in `contract-runner`, the folder property in the Maven and Gradle plugins, the retired undeclared-provider mode warns. Fixture tests for the three forms.
6. Swagger 2.0 converter (REQ-193, ADR-236): `src/swagger.rs` with the rules the shared fixtures cover; the fixtures `tests/fixtures/swagger2/` (expected output written once by a throwaway run of the Java converter, not committed as a tool; committed as data); a Rust test and a Java test (`contract-core`) compare each fixture with the same expected file in canonical JSON (sorted keys); a Swagger feature outside the rules is refused by name; tests for the notes text and for refusal of external references (never followed).
7. Browser import (REQ-193, ADR-233, ADR-235, ADR-237): `document` module with the YAML crate `serde_yaml_ng` 0.10.0 (limits, billion-laughs and tag fixtures; `cargo deny` before the merge); migration 0011/0008/0008 (publisher account); `Store::publish` takes a `Publisher`; the import route; the session writer check; `static/api.js` file queue; tests: three files attach three definitions (Q1: endpoint definition of the version), a folder attaches all, a non-definition refused with its name, a Swagger 2.0 file converted and attached equal to its fixture, a writer of another team refused (403), a reader refused, a cross-site form (no JSON content type) refused, a YAML tag refused.
8. Documents: the Documenter updates the human docs and the business index; the Principal Engineer runs the final gate.

## Non-functional targets (1.2.0, assumptions, to measure with `tests/measure.rs` at release)

- Paged list (100 rows of 10,000) p95 under 300 ms on PostgreSQL; the unpaged list keeps its 0.6.1 figure.
- Service page with 500 runs of the service and 50 consumers under 300 ms (assumption).
- Retention pass: batches of at most 1,000 rows (summary rows in the same batch), each under 1 s; no request waits for more than one batch.
- Import: one file at most 10 MiB (the body limit of the import route); at most 500 files per import in the browser (assumption); YAML limits of ADR-237 (at most 1,000,000 values after alias expansion, no tags).
- Conversion: a 10 MiB Swagger 2.0 document converted in under 2 s on the reference server (assumption, measured at release).
- Static assets added at most 60 KB source; broker binary growth at most 500 KB (YAML crate, assumption).

## Security

- Import: session, CSRF and Origin checks as every session write; the body is JSON with the document as a string (a cross-site form cannot send `application/json`, ADR-044); the service name is checked by `model::ServiceName` from the path, the version by `model::Version`; the rule is "writer of the owning team or administrator" (Q2); the document is parsed with limits (ADR-237), converted if Swagger 2.0 (ADR-236), then checked by `definitions::check_openapi`; the publisher recorded is the account (ADR-235).
- The converter reads nothing outside the document: external references are not followed, no network, no file system; a feature it does not handle is refused by name.
- The response and the log name files and providers only, never the document content.
- Retention: administrator only, session and CSRF; every change audited; the pass writes one audit entry for each pass that deleted something (no silent loss).
- Paging: `page` and `size` parsed as positive integers; `size` at most 500; no SQL built from the input (bound parameters).
- Plugin folder: relative to the project base directory; a path that leaves it (absolute, `..`, or a link out of it) fails the goal; only regular files of at most 10 MiB with extensions `.json`, `.yaml`, `.yml`; the file name without extension checked as a provider name.
- Page text: askama escaping; no script built from data.

## Risks

- Equality of the converter is proven on the fixtures only: a Swagger 2.0 document using a feature outside the rules is refused in the browser while the plugin converts it (product consequence of Q3 option 2; listed in Future work).
- Key-value engines read all runs of a service to page them (no index): fine while retention is on; with retention off the list grows (measure at release).
- The summary (`verification_latest`) is written with the run; a backfill mistake would show a wrong colour: the migration test compares the summary with a full scan.
- Q4 consequence: when the latest run of a consumer is deleted, the consumer leaves the badge; when no consumer has a run left the badge is grey `No test results` (REQ-182, ADR-223). A long retention pass can turn a red or yellow badge grey, never green.
- Retention deletes evidence (owner's choice, REQ-189, REQ-190): the audit entry of each pass keeps the trace.
- The `See all` page on a service with many runs and no retention: `COUNT(*)` per page request (index on `(service, created_at)` exists).
- The publisher change touches every table that stores `token_id` (migration 0001 lists them): the migration tests check existing rows keep their token.
- YAML in the broker is a new runtime dependency: licence, maintenance and advisories checked by `cargo deny` before the batch 7 merge.

## Crates (1.2.0)

- Broker YAML: `serde_yaml_ng` 0.10.0 (MIT, MSRV 1.64, maintained fork of archived `serde_yaml`), chosen (ADR-237). Fallback `serde_norway` 0.9.42 (MIT OR Apache-2.0, MSRV 1.71.1). Checked by the Principal Engineer with `cargo deny` and the alias fixture before the merge.
- Swagger 2.0 conversion: no crate; own module (ADR-236). `swagger-parser-rs` 0.1.0 and `roas` 0.24.1 considered and not chosen.
- No other new runtime crate in Rust. Java: no new library (Jackson already in `contract-core`/`contract-runner`); JUnit reads the fixtures from the repository folder.

## Ordered implementation (summary for the Principal Engineer; tests per REQ in each business file)

1. Batch 1: `paging`, paged `Store` reads in the memory engine and PostgreSQL, the REST routes, `X-Total-Count`, the admin list routes; tests REQ-191 (250 items: unpaged 250, page 3 size 100 gives 50, page 4 none, total 250), REQ-192 (101 users: two pages, second with one; teams the same).
2. Batch 2: migrations and `verification_latest` writes in `add_run` (SQL same transaction, KV `transact`); backfill test; `badge_pairs`; `verification::badge`; `retention` pass and policy (the pass deletes a summary row with its run); routes `GET/PUT /api/v1/admin/settings/retention`; the `/config/retention` area; tests REQ-189 (old run gone, run with 200 newer gone, newest 200 kept, the latest run of a pair gone when it meets a rule and its consumer leaves the badge until the next run, switch off deletes nothing), REQ-190 (old entries of the three kinds gone, newer kept, switch off keeps all).
3. Batch 3: `web/service.rs` page data and template; `runs_page`; `/services/{service}/runs`; tests REQ-182 (four states incl. grey with no run left, other-environment run counted, red wins, a removed run does not count), REQ-184 (seven runs: five rows, each with status text and findings), REQ-185 (six runs active, five grey, 101 runs two pages), REQ-186 (order in one section), REQ-183 (three controls in the section, button marks with chosen severity).
4. Batch 4: reference template buttons (REQ-187 test: four buttons, no link with these labels).
5. Batch 5: `contract-runner` verify flow: provider without definition, declaration or file is listed in the log, not a finding; folder property; `undeclaredProvider` mode ignored with a warning (REQ-188 tests: undeclared passes and is listed; three files validate three providers; a folder validates every definition; a provider without a file is not validated).
6. Batch 6: `src/swagger.rs`, fixtures, Rust and Java equality tests, refusal tests (REQ-193 part).
7. Batch 7: `document` module and limits, migration 0011/0008/0008, `Publisher`, import route, session writer check, `static/api.js`; the REQ-193 tests listed in batch 7 above.
8. Documents: the Documenter updates the human docs and the business index; the Principal Engineer runs the final gate.

## Decisions recorded at REFINE

- Q1 (ADR-233): the import is a publication of kind endpoints (`Publication::Endpoints`), the same as `PUT .../endpoints`; no new stored kind.
- Q2 (ADR-233): writers of the owning team and administrators; readers refused.
- Q3 (ADR-236): the broker converts Swagger 2.0 in the browser import; the plugin's converter stays as it is (it is not changed in 1.2.0); the publish route `PUT .../endpoints` still refuses Swagger 2.0 (unchanged, REQ-009).
- Q4 (ADR-222, ADR-231): the latest run of a pair is deleted when it meets a retention rule; no exception for REQ-189; REQ-190 has no exception (ADR-230).

## Open questions

None. Business-side wording of REQ-189 and REQ-190 is being updated by the Product Manager (answers Q4 and Q6).
