# Business: interaction map and faulty services (0.2.0)

The broker shows which service calls which, and lets a team mark a failing service so that the teams around it see the impact at once. The same data is available through the REST API and through MCP.

## Service aliases

- REQ-053 (implemented): A service declares an alias with `@ContractServiceName("name")` on its Spring Boot application class, usually at start-up. The Maven plugin publishes the alias with the service. An alias is unique in the broker: a second service that claims it is refused when it publishes.
- REQ-054 (implemented): `@ContractProvider` accepts either a service name or an alias. A name or alias that matches one service connects the call to that service, in the checks (REQ-018) and on the map. A name that matches nothing fails the build as before (REQ-018).

Example: service A declares `@ContractServiceName("BookingEngine")` in its main class. Service B tags its RestTemplate with `@ContractProvider("BookingEngine")`. The broker connects B's calls to A.

## Interaction map

- REQ-055 (implemented): The broker page shows a node map: one node per service, and one line between two services when the first one calls the second one. The part of the line near the caller is yellow, the part near the callee is green. A legend beside the map explains the colours. The graphics stay minimal.

## Faulty services

- REQ-056 (implemented): On the map, a writer or an administrator clicks a service and, in the map's side panel, sets it faulty or clears it. The faulty state, who set it and when are stored, survive a restart, and are shown on the map.
- REQ-057 (implemented): While a service is faulty, every service that sends requests to it shows a red notification, and every service it sends requests to shows a yellow notification. Notifications show on the map and are returned by the REST API and MCP. They reach direct callers and direct dependencies only. They end when the fault is cleared.
- REQ-058 (implemented): The REST API lists the map (services, aliases, calls), the faulty services and their notifications, and sets or clears a faulty state. A change needs a team write token that covers the service (REQ-031). Reads stay open (REQ-006).
- REQ-059 (implemented): The broker offers a Model Context Protocol (MCP) endpoint with the same operations as REQ-058 and the same token rules, for assistants and tools that speak MCP.

## Outages and severity (0.3.0)

- REQ-065 (implemented): A service that goes down declares it to the broker through the REST endpoint, or through the MCP endpoint (REQ-166), naming the service. The broker marks the service faulty (REQ-056; a team write token covering the service, REQ-058) and answers with the services that may be affected: its direct neighbours on the map, in both directions, as JSON `{"affectedComponents": [{"name", "severity", "affectedFunctionality": [{"type": "consumer" or "producer", "endpoint"}]}]}`. The type is `consumer` when the affected service calls the down service, and `producer` when the down service calls it.
- REQ-066 (implemented): Only services that call the down service get the severity of their calls to it (REQ-067). A service that the down service calls always gets `WARNING`.
- REQ-067 (implemented): `@ContractProvider` takes a `severity` value, `WARNING`, `HIGH` (default) or `CRITICAL`: the severity sent to a caller when that provider is unavailable. When a caller has several calls to the down service, its severity is the highest value among them, a call without a `severity` counting as `HIGH`: `CRITICAL` if any call says so, `WARNING` only if all calls say `WARNING`, otherwise `HIGH`.
- REQ-166 (implemented): The MCP endpoint declares an outage with the operation of REQ-065: it marks the service faulty and returns the affected components in the same shape, with the same team token rule as REQ-058 and REQ-031. The outage is written to the outage history as the REST call is.

## Map layout and filters (0.4.0)

- REQ-074 (implemented): The map shows its services wrapped per team: one group per team, holding the team's services. Lines between services of different groups are kept.
- REQ-075 (implemented): The map has filters: `Faulty` (faulty services), `Impacted` (services with a red or yellow notification), `Healthy` (services with neither a fault nor a notification), a dropdown of teams, and a search by service name. The status filters (Faulty, Impacted, Healthy) match a service when any selected one applies; the team and name filters narrow the result further. The page shows which filters are on.

## API page (0.4.0)

- REQ-076 (implemented): The menu API shows the endpoint definitions of every registered service: for each service its latest published version and team, and for each endpoint the HTTP method, the path and the operation summary, with a link to the service's full OpenAPI document. The page is shown to readers, writers and administrators (REQ-007).
- REQ-077 (implemented): Clicking a service on the map opens the API page filtered to that service. The API page filters are: service, team, HTTP method, text in the path, and version (the latest by default). The filters combine together.

## Decisions

- A faulty mark is a signal only: it does not fail a build, change a verification result or block a deployment.
- People or tools set faults; the broker never detects a failure itself.
- The map uses the latest published client definition of each service (assumption).
- Red reaches the services that call the faulty one; yellow reaches the services it calls. The request says "those receiving requests to the faulty component" for yellow; this reading (its dependencies) is the one that makes the notification useful (assumption).
- A component that both calls and is called by the down service appears once, with the higher severity (REQ-066).
- A page change needs the writer or administrator role (REQ-040).
- Accepted departures at 0.4.0: the map stays at `/map`; marking a fault is done in the map's side panel (REQ-056). An API or MCP change needs a team token covering the service, so the change is attributed to a team.

## Known limitations

- A faulty mark stays until someone clears it, even after the service recovers.
- A service with no published client definition appears on the map without lines.
- Notifications are not sent to people; a team must look at the map or the API to see them.
- Removing a team takes its services and their lines off the map until their team's build registers them again (REQ-081).

## Requirements (1.1.0)

- REQ-167 (implemented): The API page shows the OpenAPI document of the chosen service version as a Swagger-style reference: operations grouped by tag, each one expandable, with its parameters, request body and response schemas. The view is served by the broker and needs no outside address, so it works on a machine without internet access. The link to the full document (REQ-076) stays. Requests cannot be sent from it. Accepted when a test loads a document with two tags and finds every operation and schema, and the page refers to no external address.
- REQ-169 (implemented): A faulty service has a description and a severity. The description is free text, optional, at most 500 characters. The severity is `WARNING`, `HIGH` or `CRITICAL` (the values of REQ-067), with the dropdown defaulted to `HIGH`. A writer or an administrator sets both on the service page (REQ-168) and in the map's side panel (REQ-056). They are stored with who set them and when, and survive a restart; clearing the fault removes them. The REST API and MCP return both fields (REQ-058, REQ-059). Accepted when a fault set without a severity is stored as `HIGH`, a description of 501 characters is refused, and the API returns the description and the severity.
- REQ-170 (implemented): The map shows, for each faulty service, its severity as a badge on the node and its description in the side panel, in full. The notifications of REQ-057 keep their colours; the severity does not change them. Accepted when the map data for a faulty service carries its description and severity, and the side panel shows both.

## Decisions (1.1.0)

- The fault severity uses the values and the default of REQ-067 (MINOR); it is shown, and it does not change the red and yellow notifications (MINOR).
- The API page shows the document with a Swagger-style view that the broker serves itself. The "try it out" calls of Swagger UI are not included (MINOR).
