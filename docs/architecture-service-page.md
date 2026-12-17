# Architecture: service page, verification runs and reference buttons (1.2.0)

Business rules: [service page](business-ui.md) (REQ-182 to REQ-186), [API reference](business-map.md) (REQ-187). Decisions ADR-222 to ADR-225 and ADR-234 in the private notes; the batches are in the plan.

## Header badges (REQ-182)

- The header keeps the faulty badge and adds one test badge next to it: green `All tests pass`, yellow `Not all tests pass`, red `All consumers broken`, grey `No test results`. Each has an icon and its text (REQ-168).
- Data: the summary rows of `verification_latest` whose provider is the service (`Store::badge_pairs`), one per consumer, from the consumer's latest run in any environment (ADR-222).
- Rule: `verification::badge` (pure, ADR-223). A consumer is failing when its latest run has a finding with status `fail` for that consumer and provider. Red when every consumer is failing (it wins); yellow when one is; green when a consumer has a run and neither holds; grey `No test results` when no consumer has a run left (REQ-182).

## Sections of the page (REQ-183 to REQ-186)

Order on the page: header (name, team, alias, latest version, faulty badge, test badge), then the sections below. Expandable sections are native `details` elements, collapsed by default (ADR-225).

1. **Report as faulty** (REQ-183). Collapsed. Expanded: the severity list (`WARNING`, `HIGH`, `CRITICAL`, default `HIGH`), the reason text box (the description of REQ-169, at most 500 characters) and a red button that marks the service faulty through the existing route (`PUT /api/v1/admin/services/{service}/fault`, ADR-209). Readers see the state only. The map's side panel keeps its own controls.
2. **Verification results** (REQ-184). Shows the last five runs of the service whatever their outcome, newest first, one row per run: icon, text status (`passed`, `failed`, `warning`), date and environment. Each row is a `details` element; expanded, it lists the run's findings (check, consumer, provider, call, counterpart version, message); a run with no findings says so. Data: `Store::runs(service, 5)`.
3. **See all** (REQ-185). Lower right of the results section. Active when the service has more than five runs: a link to `/services/{service}/runs?page=N`, the runs page with 100 runs per page, previous and next links, the total stated. Otherwise a grey button, disabled (`aria-disabled`), with no link.
4. **Version, deployments, callers and callees** (REQ-186). One collapsed section that holds, in this order: the latest version, the deployments per environment (REQ-003), the services that call the service (`callers_of`), the services it calls (`clients_of`). Every service name is a link (as ADR-210).

## The runs page

- Route `GET /services/{service}/runs?page=N` (session, reader or higher, as the service page). The same rows as the results section, with their details expanded by `details` as well.
- Data: `Store::runs_page(service, offset, 100)` returns the rows and the total in one call (`COUNT` and a page of the runs ordered by identifier, newest first).
- An unknown service gives 404 with the page message; a page past the end shows an empty list with the total.

## API reference buttons (REQ-187)

- The service section of `/api/reference` shows four buttons, styled as the service page's action buttons (ADR-234): `Service page`, `On the map`, `Endpoint list`, `Full document (JSON)`. They open the same targets as the links they replace: `/services/{service}`, `/map` filtered to the service, `/teams?service=<name>#service-<name>`, the team tree on the service (REQ-077), and the full OpenAPI document (REQ-076).
- No new route and no script; the test finds the four buttons and no link with these labels.

## Limits and NFR (1.2.0, assumptions)

- The service page with 500 runs of the service and 50 consumers renders in under 300 ms on the reference server (to measure).
- The test badge reads one row per consumer, never the runs.
- The page keeps its no-script rule: the reference page and the service page load no script for these sections; the fault form still uses `static/service.js` as in 1.1.0.
- Q4 (answered): when retention deletes the latest run of a consumer, that consumer leaves the badge until its next run (ADR-222); with no consumer left, the badge is grey `No test results` (REQ-182, ADR-223).
