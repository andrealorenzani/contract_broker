# Usage: pages

The web pages of the broker, and the features that appear on them. The configuration page is described in [configuration](usage-configuration.md#configuration-page).

The top menu has five entries: Teams, Map, API, History and Configuration. Each entry opens its own page. An entry with several areas lists them in a side menu, and each area has its own address.

- `/login`: sign-in. A signed-out visit to `/config` goes to this page.
- `/`, and the service pages: the data pages, for `reader` and higher. The page shows whether a database is connected.
- `/teams`: the team tree. It lists the teams; a team opens to its microservices, a microservice to its APIs, and an API to its endpoints, each endpoint with the microservices that call it. `/teams/{team}` redirects here. The `Endpoint list` button of the service reference (`/api/reference`) opens `/teams?service=<name>#service-<name>`, the team tree on that service.
- `/services/{service}`: the service page, reached from the map, the API page and the team tree. It has a header with the service name, team, alias, latest version and status, links to the map, the API page, the service's history and its team, the fault form, and the verification results, one row per check.
- `/map`: the interaction map, described below.
- `/api`: the API page, a table of all the APIs with their team, microservice, callers and the time of the last change; an API opens its endpoint list at `/apis/{service}/{api}`. `/api/reference` is the Swagger-style reference of the chosen version, a view only: it sends no request. Writers and administrators can also use `Add external API` on this page: one file, many files or a folder of Swagger 2.0 or OpenAPI 3 definitions (at most 500 files); the file name without extension is the service name, and the page lists what it will replace and asks first.
- `/history`: redirects to `/history/outages`. Its areas, for signed-in readers, are `/history/outages` (outages and fault changes), `/history/broken` (broken contracts) and `/history/changes` (configuration changes, filtered with `?kind=`).
- `/config`: the Configuration entry. Its side menu has seven areas: `/config/teams`, `/config/users`, `/config/running` (running settings), `/config/database`, `/config/startup` (start-up settings) and `/config/certificates` and `/config/retention`. An area is shown only when the role allows it.

Without a configured database the broker opens a set-up screen on the launcher start (see [broker](usage-broker.md#starting-with-a-double-click)).

## Interaction map and faults

The broker page draws one node per service and a line between two services when the first calls the second; the part near the caller is yellow and the part near the callee is green. A writer or an administrator sets a service faulty or clears it, on the service page or in the map's side panel. A fault has a severity, `WARNING`, `HIGH` or `CRITICAL` (`HIGH` when left out), and a description of up to 500 characters, optional. The map shows the severity as a badge on the node and the description in full in the side panel. The faulty state, its severity, its description, who set it and when survive a restart; clearing the fault removes them. While a fault lasts, the direct callers of the service show a red notification and its direct dependencies show a yellow one; the severity does not change these colours.

The REST API lists the map, the faults and the notifications, and sets or clears a fault with a write token that covers the service; reads stay open. A fault is set with `PUT /api/v1/services/{service}/fault` and its fields `severity` and `description`, and cleared with `DELETE` on the same address. The REST API and MCP return both fields. The MCP endpoint offers the same operations with the same token rules.

On the command line, `contract_broker admin fault list` prints one line per faulty service with its severity and description, and the notifications; `admin fault set <service> [--severity <WARNING|HIGH|CRITICAL>] [--description <text>]` marks a service, and `admin fault clear <service>` removes the mark.

## Outages and history

A service that goes down declares it with its team write token: `POST /api/v1/services/{service}/outage`, with an empty body or `{}`. The route is in the REST API and in MCP (`declare_outage`, since 1.0.1). The broker marks the service faulty on the map and answers with the affected components, each with a severity:

- the services that call the down service get the severity of their calls to it: `WARNING`, `HIGH` or `CRITICAL`;
- the services that the down service calls always get `WARNING`.

A provider sets the severity of its calls in the plugin with `@ContractProvider("name", severity = CRITICAL)`; the default is `HIGH`. A caller with several calls to the same provider gets the highest severity. A client definition published before 0.3.0 counts as `HIGH`. The fault stays until someone clears it with `DELETE /api/v1/services/{service}/fault`. A team declares the outage of its own services only, so a consumer cannot report a provider down with its own token.

The audit history keeps every outage declaration, every fault set or cleared (on the map, on the service page, by the API, by MCP or from the command line) and every failed verification run. It survives a restart and entries are never changed or removed:

- `GET /api/v1/history/outages?service=<name>` (open read) lists outages and fault changes;
- `GET /api/v1/history/broken-contracts?service=<name>` (open read) lists the failed verification runs with their findings;
- the `/history` areas show the same lists to signed-in readers.

Entries are newest first. `limit` defaults to 100 and is at most 500; `before` is the cursor of the last entry of the previous page.
