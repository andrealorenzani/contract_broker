# Architecture: aliases, interaction map and faulty services (0.2.0)

Business rules: [interaction map and faulty services](business-map.md) (REQ-053 to REQ-059). Decisions: ADR-074 to ADR-079.

## Service aliases (REQ-053, REQ-054)

- The Maven plugin reads `@ContractServiceName("name")` from the compiled class of the application (ASM, class-level annotation, no class loaded). Zero or one per build; two is a build error. `contract-annotations` holds the annotation (`RetentionPolicy.CLASS`, `ElementType.TYPE`), with no dependency.
- Publish (configured branch, as today): the plugin sends the alias before the clients, `PUT /api/v1/services/{service}/alias` with `{"alias": "BookingEngine"}`, or `{"alias": null}` when the class has no annotation (the publishing branch is the source of truth).
- Broker rules: an alias matches the service name pattern; an alias is unique (partial unique index); an alias and a service name share one namespace, so an alias equal to a service name is refused and a new service whose name is an alias is refused. Both checks run under one transaction-level advisory lock (`409 conflict`).
- Provider-facing routes accept a name or an alias: `GET /services/{provider}/consumers` and `GET /services/{service}/endpoints/resolve` (the provider path segment). A call whose `provider` equals a name or an alias is connected to that service in the checks (REQ-018) and on the map.
- The plugin's external files keep the provider string as written in `@ContractProvider` or the POM; no rewriting.

## Interaction map (REQ-055)

- Data: table `service_calls(service, version, provider, calls)` filled in the same transaction as the clients publication (rows of that version replaced). The migration fills it from the existing client documents.
- Map of a service: the version with clients that comes first in the latest-version order (ADR-008, the order of `latest_endpoints_version`). Edges: caller to callee, where the provider matches a service by name or alias at read time. Self-calls and providers that match nothing are not drawn.
- `GET /api/v1/map` (open read, REQ-006):

```json
{"services":[{"name":"BookingEngine","alias":"BookingEngine","faulty":null}],
 "calls":[{"caller":"web","callee":"BookingEngine","count":3}],
 "notifications":[{"service":"web","level":"red","fault":"BookingEngine"}]}
```

- The page `/map` (reader, writer or admin, as the other read pages) draws an SVG in `static/app.js`: one circle layout, services sorted by name, one node per service. Each line is two segments meeting at the middle: yellow near the caller, green near the callee. When two services call each other, the two lines are offset to the side so both show. A legend sits beside the map. Faults are marked in the map's side panel (0.4.0 departure, ADR-119). Text comes with `textContent`, no server data in `innerHTML`.
- Layout is computed in the browser, not stored: positions are stable for the same service names. No physics layout (positions would move between reloads).

## Faulty services (REQ-056, REQ-057, REQ-058)

- Table `faults(service primary key, set_by, set_at)`: current state only. `set_by` is `team <name>` (team token), `account <username>` (page) or `operator` (command line).
- Set or clear:
  - API with a team token covering the service (REQ-031): `PUT` and `DELETE /api/v1/services/{service}/fault`, 204; clearing a service that is not faulty is also 204; an unknown service is 404.
  - Page, writer or administrator, session and CSRF: `PUT` and `DELETE /api/v1/admin/services/{service}/fault`.
  - Command line: `admin fault set|clear`.
- Notifications are computed on each read from the edges and the faults (ADR-078): red for each direct caller of a faulty service, yellow for each direct callee. A service that is both gets both entries; the map shows red. They end when the fault is cleared. They reach no one by e-mail or push.
- A faulty mark changes nothing else: no build result, no verification, no deployment (business rule).
- `GET /api/v1/faults` (open read): the faults with their notifications.

## MCP endpoint (REQ-059)

- `POST /mcp`, the Model Context Protocol Streamable HTTP transport, through the official Rust SDK `rmcp` 3.12.1 (Apache-2.0, MSRV 1.88), stateless with JSON responses: no session is kept in memory, so several instances can share one database (ADR-079).
- Tools: `broker_map` and `broker_faults` (open reads, same data as the REST routes); `set_fault` and `clear_fault` with the argument `service`. The team token goes in the HTTP header `Authorization: Bearer <token>` of the MCP request, never in a tool argument, so it stays out of tool results and logs.
- Token rules as REQ-058. Errors come back as tool errors with the same messages as the REST API.
- Origin and Host are checked on `/mcp` (the Streamable HTTP rule against DNS rebinding); an Origin that is not the broker's own is refused with 403 unless absent (non-browser clients send none).
- Without a database every MCP call returns `503 no_database` before the protocol layer.

## REST additions (summary)

| Route | Who | Result |
|---|---|---|
| `GET /api/v1/map`, `GET /api/v1/faults` | anyone | map, faults and notifications |
| `PUT /api/v1/services/{service}/alias` | team token covering the service | 204; 409 when taken or equal to a name; 422 invalid |
| `PUT`, `DELETE /api/v1/services/{service}/fault` | team token covering the service | 204 |
| `PUT`, `DELETE /api/v1/admin/services/{service}/fault` | session, writer or administrator, CSRF | 204 |
| `GET /api/v1/status` | anyone; details with a session | connected yes or no for anyone; host, port, name and user only to a signed-in user (ADR-085) |

Error codes added: `503 no_database` (every route but status and set-up), `403 forbidden_host` (launcher and plain HTTP mode), `409 conflict` for aliases.

## Data model additions (migration `0003`)

- `services.alias text null`, partial unique index on `alias` where not null, format check.
- `service_calls(service, version, provider, calls integer > 0)`, primary key `(service, version, provider)`, foreign key to `service_versions`, index on `provider`.
- `faults(service primary key references services, set_by text, set_at timestamptz)`.

## Non-functional targets (0.2.0, assumptions, not measured)

- Map read: p95 under 300 ms for 500 services and 5,000 calls on the reference 2-vCPU server with a local PostgreSQL.
- Map page: 500 nodes drawn in under 1 s in a current browser.
- Fault change: visible on the next read; no cache.
- MCP call: same latency targets as the REST route.

## Security points

- A team token sets faults only for its services; the mark records the team; no automatic action follows.
- Tokens in MCP are HTTP headers only; Origin and Host checked; no tool can read a token or a document body.
- Prompt injection through an assistant can only mark or clear a fault (signal only): the impact is limited to notifications, which the team reads and clears.
- Reads stay open by business rule; the network control stays with the operator.

## Components

| Module | Role (0.2.0) |
|---|---|
| `map` | pure function: from the edges, the services and the faults, the map and the notifications (unit tested without a database) |
| `mcp` | the MCP tool set over `rmcp`, mounted in the router; token from the header |
| `store::postgres` | aliases (with advisory lock), `service_calls` written at clients publication, provider matching by name or alias, faults |
| `api` | the routes of the table above |
| `web`, `static/app.js` | the map page and its drawing; fault buttons on the page for writers and administrators |
| `admin` | `fault` commands |
| `auth` | token scope check reused by the alias and fault routes |

## Tests (for feature coverage)

- `map`: edges, direction, self-calls and unmatched providers left out, both-directions pair, red over yellow, notifications end with the fault (REQ-055, REQ-057).
- Store with testcontainers: alias uniqueness, alias equal to a name refused both ways, rename frees the old alias, resolution by alias in consumers and resolve routes, migration backfill (REQ-053, REQ-054).
- API: token scope on alias and fault routes, 403 for another team, 404 unknown service, session route with CSRF (REQ-058).
- Faults persist across a store reconnect (REQ-056).
- MCP: tools listed, `broker_map` without a token, `set_fault` with and without a covering token, Origin refused, no database gives 503 (REQ-059).
- Page: map page sets the CSP and the script, the legend text is present (REQ-055); the drawing itself has no automated test (manual check at release).
- Java: `ContractServiceName` read by the analysis, alias published before the clients (REQ-053).

## Known limitations

- A faulty mark stays until cleared.
- A service without a published client definition has no lines.
- Only direct neighbours are notified.
- The map is drawn in the browser; very large maps (thousands of services) are not targeted.

## 1.0.1 (planned): outage over MCP (REQ-166)

- One operation for both: `api::outage::declare(state, token, service)` (moved out of the REST handler of REQ-065, ADR-201). The REST route and the MCP tool `declare_outage` call it; the token rule is the one of REQ-058 and REQ-031 (`Authorization` header); the answer is the REQ-065 JSON; one outage history entry per call.
- Test: MCP and REST give the same answer for the same service; another team's token is refused; the tool is listed.
- The map shows the API version of each call as derived from its path ([versions](architecture-versions.md)).
