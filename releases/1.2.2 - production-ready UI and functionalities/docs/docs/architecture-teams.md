# Architecture: teams, ownership and registration (0.4.0)

Business rules: [teams and services](business-broker.md) (REQ-030, REQ-031, REQ-072). Interface: [interface](architecture-ui.md).

## Ownership instead of grants

- A team's write token identifies the team. Every service belongs to one team: the team whose token registered it.
- `services.team_id` (nullable) holds the owner. The grant table `team_services` is dropped: there are no grants (ADR-102).
- A write (publish, deployment, external file, verification, alias, fault, outage) needs a token whose team owns the service; otherwise 403. A write to a service that does not exist is 404: the registration route creates a service for the token team (user answer Q1, REFINE 1); the only other creator is the browser import of 1.2.0, which creates an unowned service (ADR-233).
- Migration of existing data (ADR-104): each service takes the team with the lowest id among its former grants. A service with no grant stays unowned.

## Registration

- Route `PUT /api/v1/services/{service}/registration`, team token, body `{"alias": "name"}` or `{}` (ADR-103):
  - unknown or unowned service: created or claimed for the token's team, with the alias; 201;
  - owned by the token's team: the alias is set if given; 204;
  - owned by another team: 403 `forbidden`;
  - alias already held by another service or equal to a service name: 409 `conflict`; invalid name: 422.
- The Maven plugin calls it first in the verify and publish phases (REQ-072), so the first build of a new service registers it.
- The check and the insert run in one transaction (SQL engines: a unique name and alias; key-value engines: a create-if-absent reservation, as ADR-094). Two teams registering the same name at once: one wins, the other gets 409 or 403.
- Name and alias share one namespace (REQ-053, ADR-074).

## Teams and tokens

- Teams are created by a writer or an administrator on the configuration page; one active write token per team, shown once, SHA-256 stored (ADR-036, ADR-052). Unchanged in 0.4.0.
- Removing a team (REQ-081, ADR-113): its token is revoked at once and its services are deleted with their data; the name stays reserved. Reassignment of a service by an administrator: REQ-082, ADR-114. Details in [removal](architecture-removal.md).
- Reads: `GET /api/v1/teams` lists the teams with their service names (removed teams omitted); `GET /api/v1/teams/{team}` returns one team and its services (404 for an unknown or removed team). Both are open reads (REQ-006).
- `GET /api/v1/services` and `GET /api/v1/map` carry the owner `team` of each service (`null` when unowned).

## Key-value engines

- As built, the owner's team name lives in the names record `meta/names` only; every write checks it in the same atomic `transact` (ADR-117, [removal](architecture-removal.md)). Former grants are read once at start-up: the owner is the granted team with the first name in byte order (departure, ADR-119; SQL engines use the lowest team id, ADR-104). A service with no owner is unowned.

## Decisions

- ADR-102 owner instead of grants; ADR-103 explicit registration route; ADR-104 migration to the lowest-id team; ADR-105 unowned services (removed teams: superseded by ADR-113); ADR-113 to ADR-120 in [removal](architecture-removal.md).
- Alternatives refused: implicit creation on every write (hides the first-time registration, and a verify without publish would register silently); keeping grants beside owners (two sources of truth); a service-name prefix per team (changes every name).
