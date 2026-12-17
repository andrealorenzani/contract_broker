# Architecture: navigation of teams, APIs and endpoints (2.1.0)

Business rules: [navigation, REQ-215 to REQ-217](business-navigation.md); the map is unchanged ([map](architecture-map.md)). Decisions ADR-268 to ADR-270 and ADR-269 (changed time).

## Pages and routes

| Page | Route | Content | Script |
|---|---|---|---|
| Teams (tree) | `GET /teams` | teams, then their microservices, then their APIs, then endpoints with callers | none (nested `details`/`summary`) |
| Team link | `GET /teams/{team}` | redirect to `/teams#team-<name>` (REQ-073 superseded) | none |
| API table | `GET /api` | one row per API: team, microservice, callers (microservices), changed time | none |
| Endpoint list | `GET /apis/{service}/{api}` | one row per endpoint: method, path, summary, callers | none |
| Reference (REQ-187) | `GET /api/reference` | full OpenAPI reference, unchanged | existing |

- The tree shows the services with no team under the group `No team` (external APIs, REQ-188, and services imported by REQ-193).
- An API is one group of operations of a service's definition, by its tags (REQ-167); operations with no tag belong to an API named after the service (ADR-270).
- The reassignment form (REQ-082) for administrators sits in the microservice row; the removal of a team stays on the configuration page.
- The service page (REQ-168) is linked from each microservice row.

## Data

- Tree: teams, services and their team (existing), the API groups of each service's latest definition (grouping of `swagger`, REQ-167), the callers of each service (`clients_of`, existing).
- Endpoint callers: the client definitions that call the service, matched by method and path template (port of the `PathTemplate` rules of `contract-core`, one fixture set shared by both tests).
- API table: `callers` are the callers of any operation of the API; `changed time` comes from the table `api_state`.

## api_state (ADR-269)

- Table `api_state` (migration `0012_api_state.sql` in `migrations/sqlite`, `postgres`, `mysql`; a key-value item in the key-value engines; a map in the memory store): service, API name, digest, changed time. Primary key service and API name.
- Digest: SHA-256 of the canonical JSON of the API's operations (sorted keys, `sha2`, existing).
- Publish: in the same transaction as the definition, each API digest is compared with its row; a difference, or a new row, sets the changed time to the publish time. A republication of the same definition changes nothing.
- Start-up: the history before 2.1.0 is filled once, in batches of 50 services, from the stored versions in publish order; an interrupted fill resumes at the next start. Until a row exists, the changed time is the first publication of the service.

## Navigation module

`src/navigation.rs` (pure, no I/O): `tree` builds the teams with their services, APIs and endpoints; `api_rows` builds the table; `endpoints` builds the endpoint list with the callers. `web.rs` renders them with askama templates (`templates/teams.html`, `api.html`, `api_endpoints.html`). The old team page and the API filters are removed; their tests change with the new pages (REQ-073, REQ-076, REQ-077, REQ-187).

## Non-functional targets (assumptions, to measure)

- Tree, API table and endpoint list under 300 ms for 200 services, 10 APIs each, 20 endpoints each.
- The API table reads `api_state` only: one indexed read per API, no document read.
- Publish adds one pass over the definition for the digests.

## Limits

- An API name equal to a service name merges the untagged operations with the tagged group of the same name.
- Search is not in 2.1.0.
- The changed time before 2.1.0 is the first publication until the start-up fill has run.
