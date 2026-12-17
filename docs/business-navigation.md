# Business: navigation of teams, APIs and endpoints (2.1.0)

A team owns microservices; a microservice exposes APIs and endpoints, and calls the endpoints of other microservices. The web page follows that order, so that a reader starts from a team, or from "no team" for external APIs, and reaches the endpoints and their callers without a separate search.

## Users

- **Readers, writers and administrators** who look for what a team exposes, and which other services depend on an endpoint before they change it.

## Requirements

- REQ-215 (implemented): The Teams menu lists the teams. Clicking a team expands it in place to its microservices; a microservice expands in place to its APIs; an API opens its endpoint list. Services with no team (external APIs, REQ-188, and services imported by REQ-193) are listed under a group `No team`. Accepted when a test with two teams and one service without a team finds each level expanding on the same page, and the group `No team` listing that service.
- REQ-216 (implemented): The API page is a table of all APIs of all teams, one row per API, with four columns: team, microservice, the microservices that call it, and when it last changed (the publish time of the latest of the 10 newest versions of the service whose definition of that API differs from the one before; computed when the page is read). The page has no other control except the `Add external API` import (REQ-193), which it keeps. Accepted when a test with three APIs finds three rows with the four columns, and the changed time of an API that changed in version 2 is the publish time of version 2.
- REQ-217 (implemented): The endpoint list of an API shows each endpoint (HTTP method, path, operation summary) and, on each row, the microservices that call that endpoint, from the client definitions (REQ-013). Accepted when a test with two consumers of one endpoint lists both on that endpoint's row, and lists no caller on another endpoint of the same API.

## Decisions (PLAN 2.1.0)

- An API is one group of operations of a service's OpenAPI document, as the document's tags group them (REQ-167). An operation without a tag belongs to an API named after the service (MINOR). Reason: the document already groups its operations this way, and a microservice with one API would make the middle level empty.
- The team tree replaces the team page (REQ-073); the service page (REQ-168) is reached from the tree and keeps its content (MINOR).
- The API page has no filters, as the owner asked for a table only; the map keeps its filters (MINOR).
- The map (REQ-055 to REQ-075) stays as it is (owner's request).
- Superseded in part: REQ-073 (team page), REQ-076 and REQ-077 (table and filters of the API page), REQ-187 (endpoint link). Their tests describe the old pages and must be changed with the new ones.

## Out of scope (2.1.0)

- Editing definitions or faults from the tree.
- Search over the table or the tree.

## Known limitations (expected)

- The changed time is the publish time of a version, not a diff of the text (MINOR).
- A team with no published service shows an empty tree.
