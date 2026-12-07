# Architect plan 0.4.0 (simplified setup, teams, map and API pages)

Human docs: [teams](../docs/architecture-teams.md), [interface](../docs/architecture-ui.md), [listeners](../docs/architecture-listeners.md). ADRs: ADR-100 to ADR-112 in `ai-docs/architecture.md`. Business: REQ-015, REQ-030, REQ-031, REQ-039 to REQ-040, REQ-043 to REQ-045, REQ-051, REQ-072 to REQ-080.

## Approach

1. Listeners: the main listener is HTTPS when a certificate and key are set, plain otherwise; an optional token listener (`server.http_listen`) serves token calls over plain HTTP next to it. Every plain connection is routed by its peer address (loopback: all routes; other: token subset) (ADR-100, ADR-101).
2. Ownership: a team's token identifies the team; `services.team_id` is the owner; grants are removed; `PUT /api/v1/services/{service}/registration` registers or claims a service (ADR-102, ADR-103). Migration: lowest-id granted team, else unowned (ADR-104, ADR-105).
3. Pages: Teams, Team, Map (grouped, filtered), API (filtered), Configuration (five sections), Account (ADR-106 to ADR-110).
4. Admin: create users (ADR-111), running and start-up settings saved to the settings file (ADR-109).
5. Plugin: registration call first in verify and publish; no refusal of plain HTTP (ADR-112).
6. No new crate (ADR-112).

## Components touched

| Component (Rust module) | Change |
|---|---|
| `transport` | second plain listener; peer-based route filter; start-up warning; HSTS only on HTTPS |
| `config` / `settings` | `server.http_listen` / `CONTRACTBROKER_HTTP_LISTEN`; running and start-up settings writable through the admin API |
| `auth` | token to team; owner check; no grant check |
| `store` (3 traits, all engines) | `register_service`, `owner_of`, `list_teams`, `list_endpoints`, `create_user`, `remove grant` gone; migrations `0004` per SQL engine; KV record field `team` |
| `routes` (services, teams, endpoints, admin) | registration route; `GET /teams`, `GET /teams/{team}`, `GET /endpoints`; `POST /admin/users`; `PUT /admin/settings/running|startup`; grant routes removed; `team` in services and map JSON |
| `static/app.js`, `static/style.css` | menu, Teams, Map grouping and filters, API page, Account page, Configuration sections, full width |
| `cli` (`admin`) | `team grant` removed; `user add` added (parity, ADR-073) |
| Java `java/` plugin | registration call before verify and publish; no refusal of `http://`; `allowInsecureHttp` ignored |
| `example/` POMs and READMEs | no `contractbroker.skip` setting in the POMs (REQ-080) |
| `container` | token listener off unless set; certificate still required |

## Ordered steps for the Principal Engineer

1. Storage: migration `0004` in `migrations/{postgres,mysql,sqlite,cassandra,dynamodb,redis,...}` as the engine allows: add `services.team_id` (FK, nullable), backfill from `team_services` (min team id per service), drop `team_services`. KV engines: record field `team`, no migration of data needed beyond reading the old grants (one-time backfill at start-up, in the same compare-and-set pattern). Tests: migration backfill on SQLite and PostgreSQL; conformance suite (`tests/store_conformance/`) for registration race (one winner), owner check, alias conflict, unowned claim.
2. `auth`: token to team; owner check per write; registration route `PUT /api/v1/services/{service}/registration` (201/204/403/409/422). Tests: one per status; REQ-004, REQ-031, REQ-072 annotated; a write to an unowned service without registration is 403 (not 404 for an existing name).
3. Read routes: `GET /api/v1/teams`, `GET /api/v1/teams/{team}`, `GET /api/v1/endpoints` (filters, 1000 cap, `truncated`, version default latest per service); `team` field in services and map. Tests: REQ-073, REQ-076, REQ-077, REQ-074 (JSON side).
4. Admin routes: `POST /api/v1/admin/users` (admin, CSRF, temporary password, 201); `PUT /api/v1/admin/settings/running` and `.../startup` (admin, CSRF, validated, file written atomically, 204); grant routes return 404 (removed). Tests: REQ-078 (role gating per section: writer refused on admin routes), REQ-051, REQ-030.
5. Transport: `http_listen` listener; peer filter (`403 https_required`); start-up warning; HSTS only on HTTPS; loopback Host check on loopback peers. Tests: REQ-045 (non-loopback plain: login 403, page 403, token write accepted, read accepted; loopback plain: login accepted; HTTPS: HSTS present), REQ-044, REQ-043; the same answers for a plain main listener on a non-loopback address without a certificate (Q2).
6. Settings: keys and env overrides; `http_listen` validated; the start-up check for cert/key pair unchanged. Tests: REQ-051, REQ-052.
7. Interface (`static/app.js`, `static/style.css`): menu (Teams before Map, user name at right to `/account`), Teams and Team pages, Map grouping (one circle per team, `No team` group, lines kept) and filters (status any-of, team, name; filter state shown), API page (filters, link from map `/api?service=`), Account page (role gate exempt, forced change redirects to `/account`), Configuration (five full-width panels, shown per role). Tests: the Rust tests check the served HTML and asset contain the menu, the filter controls and the section names (REQ-073, REQ-074, REQ-075, REQ-077, REQ-078, REQ-079); the filter logic is a pure function in `app.js` (risk: no JS test runner, see below).
8. Plugin (`java/`): registration call (`PUT .../registration`, body with alias) before the verify and publish goals; token from `CONTRACTBROKER_TOKEN` or `contractbroker.token`; warning for non-loopback `http://`; `allowInsecureHttp` no longer read. JUnit tests with the existing HTTP stub: REQ-072 (call order), REQ-015 (no refusal, warning, property ignored).
9. CLI: remove `admin team grant`; add `admin user add <name> <role>` (temporary password from stdin). Tests: REQ-050 parity.
10. Examples: remove the skip setting from `example/` POMs; the READMEs (documenter) then show the commands as written. Test: a Java or Rust test reads the example POMs and fails if `contractbroker.skip` is set there (REQ-080).
11. Feature coverage: every REQ marked implemented in 0.4.0 has a `// covers:` test.
12. Quality gate (Principal Engineer, once): fmt, clippy, test, coverage 85 (Rust and Java), feature coverage.

## Security targets (0.4.0)

- Token calls over plain HTTP from any peer: accepted by decision; no other credential crosses plain from a non-loopback peer (test: 403 on sign-in from non-loopback plain).
- Route filter decided per connection (ADR-101); no request header can widen it.
- Owner check in the same transaction as the write (no time-of-check gap).
- Registration cannot take another team's service or alias (409/403, one winner under race).
- Team tokens remain hashed; the plugin never logs the token; the warning names the address, not the token.

## NFR targets (0.4.0, assumptions, not measured)

- Registration route: under 50 ms on the reference database (assumption).
- API endpoint query: under 300 ms for 10 000 rows; cap 1000 rows per answer.
- Map: 500 services rendered in under 1 s; filters instant (client-side).
- Migration of an existing database: under 5 s for 10 000 services (assumption); runs once at start-up in one transaction on SQL engines.

## Risks (for later)

- Client-side filter logic has no JavaScript test runner in CI: covered only by the served-asset checks; move the logic to a tested Rust function or add a JS test later (future work).
- Migration choice (lowest-id team) may give a service to a team that did not publish it; the changelog must say so; reassignment is future work.
- A removed team's services stay unwritable (ADR-105).
- Plain token calls expose the token on the network when `http_listen` or no-certificate mode is used on a shared network (accepted by user decision; warnings in place).
- Old clients (0.3.0 plugin) call verify without a registration: they keep working only for services already owned; unowned services need the 0.4.0 plugin.

## Answers (REFINE 1; no question open)

- Q1 answered (user: A): a token writes only the services its team owns (REQ-031); an unknown service is registered to that team by the registration route (ADR-103). A write never creates a service (404 for an unknown name, as business REQ-031 says). Recorded in ADR-102 and ADR-103.
- Q2 answered (user: A): without a certificate the main listener is plain on any address; non-loopback peers get token calls and reads only; login and web page are for loopback peers only (ADR-100, ADR-101). Consequence accepted by the user: team tokens travel in clear on the network in that mode.
- Business note for the Product Manager: REQ-044 still says plain HTTP is served "only when the operator sets a plain HTTP address"; the Q2 answer makes the plain main listener (no certificate) serve token calls and reads on any address. Wording to align in `docs/business-broker.md`.
- [TECHNICAL] decided: owner of an existing service with several former grants is the lowest team id; unowned services are claimed only through the registration route; removed teams keep their services; the token listener is off by default; `server.http_listen` name; the admin user creation route; the account page is exempt from the role gate.

## REFINE 2 (user decision, 0.4.0; REQ-081, REQ-082, REQ-036 rewritten)

User decision, verbatim: "When a team is removed, you can safely remove the services, if a team will get them reassigned, they will build the service with a new token and this will fix everything. An admin can assign services to another team also. Document all the other departs". Audit histories are kept. Design: [removal](../docs/architecture-removal.md) (ADR-113 to ADR-120). Supersedes ADR-105 (removed teams keep services) and the soft part of ADR-051; the owner check moves from `auth` into each write's atomic step (ADR-115), which closes the window the 0.4.0 build relied on ("owner set once, services never deleted").

Ordered steps for the Principal Engineer (the build continues from the built 0.4.0; each step lists its tests; `// covers:` for the REQ ids):

13. Store, removal, SQL (ADR-113, ADR-116): migrations `postgres/0006_archive.sql`, `mysql/0003_archive.sql`, `sqlite/0003_archive.sql` (table `broken_archive`); removal in one transaction: lock the team (`FOR UPDATE`), lock its services by name, archive failed runs with the team name as recorded, delete the children and then the services, set `teams.removed_at`, revoke the token; `fault_events` untouched. Tests (conformance suite, all SQL engines): removal deletes definitions, deployments, results, calls, faults, notifications; archive keeps failed runs; the name stays reserved (409 on a new team); the token gives 401; `GET /teams/{team}` 404; a registration by another team starts empty. REQ-081, REQ-070.
14. Store, removal, key-value and memory (ADR-117; as built): one `KvBackend::transact` (`meta/teams` removed and token revoked, `meta/names` services marked `removing`, `meta/archived`), then the sweep per service (archive to `archive/<service>` by run id, delete collections in batches of 100, delete the aggregate, release names and aliases), repeated at start-up until nothing is left. Tests: the same behaviour as step 13 on memory, Redis, DynamoDB and Cassandra; a fault-injecting store stops after N steps and a restart completes the sweep; a write that passed its check before the flag is removed by the sweep. REQ-081.
15. Store, reassignment (ADR-114): `assign_service(service, target_team)` on every engine, lock order team then service; target unknown or removed: 404; unknown service: 404; the former token gets 403 at once. Tests: conformance; a service never assigned to a removed team; an unowned service can be assigned. REQ-082.
16. Owner check in the store (ADR-115; as built): every service write takes the team and the token; the store checks team state, token and owner in the same atomic step (SQL row locks, SQLite `BEGIN IMMEDIATE`, Redis Lua, DynamoDB `TransactWriteItems` with `ConditionCheckItem`, Cassandra one conditional batch in partition `core`, memory lock); `auth` keeps its early refusal (ADR-119 item 3). Tests: race tests (a write against a reassignment and against a removal) on every engine: each write either lands before the change or is refused (403, 401 or 404), never after; mapping tests for 401, 403, 404. REQ-031, REQ-081, REQ-082.
17. Key-value owner (ADR-117, departure ADR-119 item 4; as built): the owner lives in `meta/names` only; no copy in `services/<name>` and no start-up repair; the former-grant backfill uses the first team name. Tests: a repair after a simulated crash between the two writes; backfill test. REQ-072.
18. History read (ADR-116): `GET /api/v1/history/broken-contracts` merges the archive and the live failed runs with one cursor on (time, run id); the page `/history` shows both. Tests: paging across the two sources; archived entries after removal; no route edits or deletes an entry. REQ-069, REQ-070.
19. Transport allow-list (ADR-118, ADR-119 item 6): one list in `transport` for remote plain connections; the `Cookie` header is removed before routing; `/api/v1/setup/*` refused. Test: a test enumerates the router's routes and fails for any route that is not classified; a remote plain request with a valid session cookie gets 403 on sign-in, admin and set-up routes; token writes and reads are accepted. REQ-044, REQ-045.
20. Storage (ADR-119 item 7): the memory engine is refused when `server.http_listen` (or `--http-listen`) is not loopback, with the reason in words, as for the main listener; the set-up form does not offer it then. Tests: REQ-064, REQ-051.
21. Container (ADR-119 item 8): empty TLS variables select plain HTTP on `CONTRACTBROKER_LISTEN`; unset variables keep the mount check. The Dockerfile test checks both cases. REQ-041, REQ-044.
22. Interface (ADR-119 items 1, 2, 10, 11; ADR-120): the Teams dropdown rendered by the template for signed-in readers, the History entry in the menu, the map at `/map`, fault marking in the side panel; team removal in the Teams section with the name typed again; the team page offers the assignment to administrators. Tests: served HTML and asset checks (menu entries, the typed-name control, the assignment form for administrators only). REQ-073, REQ-056, REQ-081, REQ-082.
23. CLI (ADR-119 item 9, ADR-114, ADR-120): `admin team revoke` removed; `admin team remove` deletes the services; `admin service assign <service> <team>` added. Tests: REQ-050 parity with the interface; the removed command is refused as unknown.
24. Feature coverage and quality gate (Principal Engineer, once): REQ-081, REQ-082 and the rewritten REQ-036 have `// covers:` tests; fmt, clippy, test, coverage 85 (Rust and Java), feature coverage 100%.

## Built state (REFINE 3, removal step; no question open)

- The removal step is built as in ADR-113 to ADR-120 with the departures of ADR-119 items 3, 4, 12, 13 and 14: early owner check kept in `auth`; owner only in `meta/names`; broken-contract cursor is the run id; archived team name stored but not exposed; one "assign a service" form on the team page, administrators only.
- Key-value engines: `KvBackend::transact` is the atomic step (ADR-117 amends ADR-094). DynamoDB needs `dynamodb:ConditionCheckItem`. Cassandra keeps the records of `meta`, `services`, `faults`, `events` and `runs` in partition `core` (grows; `adopt_layout` moves 0.3.0 records). Not atomic on the key-value engines: document chunks, run numbers, publication log, a removal's stepwise deletion, reads of several records, and the outcome of a write whose answer is lost (listed in the storage and code documents).
- Human docs aligned: [removal](../docs/architecture-removal.md), [storage](../docs/architecture-storage.md).
- Risks to check later: a publication must keep its `transact` under the engine's operation limit (DynamoDB 100 items; chunks are written outside the transaction, so the transaction holds few items; not verified in the code documents); the names record in one item (DynamoDB 400 KB).

Security targets (REFINE 2): no write after a removal or a reassignment is committed (race tests on every engine); the archive is written before the deletion in the same step; no route lets a remote plain connection reach a session; no route is open by default.

NFR targets (REFINE 2, assumptions, not measured): removal of a team with 100 services under 5 s on a SQL engine; reassignment under 50 ms; the key-value sweep in batches of at most 100 items per step; the names record holds the whole name list in one item (DynamoDB 400 KB limit: about 3 000 names with long names; risk, see the removal document).

Open question: Q3 (history under a reused name, SEVERE) in `ai-docs/architecture.md`.
