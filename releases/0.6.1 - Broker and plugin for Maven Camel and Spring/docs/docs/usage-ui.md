# Usage: pages

The web pages of the broker, and the features that appear on them. The configuration page is described in [configuration](usage-configuration.md#configuration-page).

- `/login`: sign-in.
- `/`, and the service pages: the data pages, for `reader` and higher. The page shows whether a database is connected.
- `/config`: the account panel, the teams and tokens (for `writer` and `admin`), and the users and settings (for `admin`).
- `/history`: the outage and broken-contract history, for signed-in readers.
- The broker page with the interaction map, described below.

Without a configured database the broker opens a set-up screen on the launcher start (see [broker](usage-broker.md#starting-with-a-double-click)).

## Interaction map and faults

The broker page draws one node per service and a line between two services when the first calls the second; the part near the caller is yellow and the part near the callee is green. A writer or an administrator sets a service faulty or clears it on the map; the faulty state, who set it and when survive a restart. While a fault lasts, the direct callers of the service show a red notification and its direct dependencies show a yellow one. The REST API lists the map, the faults and the notifications, and sets or clears a fault with a write token that covers the service; reads stay open. The MCP endpoint offers the same operations with the same token rules.

## Outages and history

A service that goes down declares it with its team write token: `POST /api/v1/services/{service}/outage`, with an empty body or `{}`. The route is in the REST API only; the MCP endpoint does not declare outages in 0.3.0. The broker marks the service faulty on the map and answers with the affected components, each with a severity:

- the services that call the down service get the severity of their calls to it: `WARNING`, `HIGH` or `CRITICAL`;
- the services that the down service calls always get `WARNING`.

A provider sets the severity of its calls in the plugin with `@ContractProvider("name", severity = CRITICAL)`; the default is `HIGH`. A caller with several calls to the same provider gets the highest severity. A client definition published before 0.3.0 counts as `HIGH`. The fault stays until someone clears it with `DELETE /api/v1/services/{service}/fault`. A team declares the outage of its own services only, so a consumer cannot report a provider down with its own token.

The audit history keeps every outage declaration, every fault set or cleared (on the map, by the API, by MCP or from the command line) and every failed verification run. It survives a restart and entries are never changed or removed:

- `GET /api/v1/history/outages?service=<name>` (open read) lists outages and fault changes;
- `GET /api/v1/history/broken-contracts?service=<name>` (open read) lists the failed verification runs with their findings;
- the `/history` page shows both lists to signed-in readers.

Entries are newest first. `limit` defaults to 100 and is at most 500; `before` is the cursor of the last entry of the previous page.

