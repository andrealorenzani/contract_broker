# Usage: the API of the broker

The broker exposes a REST API under `/api/v1`, an MCP endpoint at `/mcp` ([MCP](usage-mcp.md)), and a health check at `/health`. The web pages are not part of the API. Every address is HTTPS on the broker; the plain HTTP listener, when switched on, serves `127.0.0.1` only.

## Rules

- **Reads are open**: the lists and the definitions can be read without an account or a token, by anyone who reaches the broker.
- **Writes need a team token**: a write that publishes a definition, records a deployment, attaches a file, stores a verification result, sets a fault or an alias, or declares an outage, sends the token of a team that covers the service in the header `Authorization: Bearer <token>`. A token of another team is refused.
- **Administration needs an administrator**: the routes under `/admin` and the setup routes need a signed-in account with the administrator role (the session of the web page, sent by the browser).
- **Lists are paged**: the lists of definitions and results accept a page number and a page size, and state the total number of items (REQ-191).

A token is issued by an administrator on the configuration page, to a team (see [Configuration](usage-configuration.md)).

## Services, versions and definitions

| Method and route | What it does | Write |
|---|---|---|
| `GET /api/v1/services` | the services, with their team and alias | |
| `GET /api/v1/services/{service}/versions` | the versions of a service | |
| `GET`, `PUT /api/v1/services/{service}/versions/{version}/endpoints` | the endpoint definition of a version (the operations, parameters and responses) | team token |
| `GET`, `PUT /api/v1/services/{service}/versions/{version}/clients` | the client definitions of a version (the calls a consumer makes) | team token |
| `GET`, `PUT /api/v1/services/{service}/versions/{version}/external/{provider}/swagger` | the Swagger or OpenAPI file of an external provider, for a version | team token |
| `GET /api/v1/services/{service}/endpoints/resolve` | which endpoint definition answers a call | |
| `GET /api/v1/endpoints` | one row for each operation of the endpoint definitions, with filters | |
| `PUT /api/v1/services/{service}/registration` | registers a service to the team of the token | team token |
| `PUT /api/v1/services/{service}/alias` | sets the alias of a service | team token |

## Deployments, verifications and consumers

| Method and route | What it does | Write |
|---|---|---|
| `PUT /api/v1/services/{service}/environments/{environment}/deployment` | records the version deployed to an environment | team token |
| `GET /api/v1/services/{service}/deployments` | the deployments per environment | |
| `POST /api/v1/services/{service}/versions/{version}/verifications` | stores the result of a verification run | team token |
| `GET /api/v1/services/{service}/verifications` | the verification results of a service | |
| `GET /api/v1/services/{service}/consumers` | the consumers of a service | |

## Teams and the map

| Method and route | What it does | Write |
|---|---|---|
| `GET /api/v1/teams` | the teams | |
| `GET /api/v1/teams/{team}` | one team, with its services | |
| `GET /api/v1/map` | the services, their aliases and calls, and the faulty services | |
| `GET /api/v1/faults` | the faulty services and the services they notify | |
| `PUT`, `DELETE /api/v1/services/{service}/fault` | sets (with a description and a severity) or clears the faulty state | team token |
| `POST /api/v1/services/{service}/outage` | declares that a service is down, and returns the affected services | team token |

The same map and fault operations are offered by the [MCP endpoint](usage-mcp.md).

## History

| Method and route | What it does |
|---|---|
| `GET /api/v1/history/outages` | the outage declarations and the changes of the faulty state |
| `GET /api/v1/history/broken-contracts` | the failed verification runs, with their findings |

## Accounts and session

| Method and route | What it does |
|---|---|
| `POST /api/v1/accounts` | registers an account |
| `POST`, `GET`, `DELETE /api/v1/session` | signs in, reads the signed-in account, signs out |
| `PUT /api/v1/session/password` | changes the password of the signed-in account |

## Setup and administration

These routes need the administrator role; the setup routes are used at the first start, before the database is ready.

| Method and route | What it does |
|---|---|
| `GET /api/v1/status` | the state of the database and of the broker |
| `POST /api/v1/setup/database/test`, `PUT /api/v1/setup/database`, `GET /api/v1/setup/database/reason` | tests and saves the database, and reads why it is not ready |
| `GET`, `POST /api/v1/admin/users`, `PUT /api/v1/admin/users/{name}/role`, `.../disabled`, `.../password` | accounts: list, add, role, disable, reset password |
| `GET`, `POST /api/v1/admin/teams`, `DELETE /api/v1/admin/teams/{team}` | teams: list, add, remove |
| `PUT /api/v1/admin/services/{service}/team` | assigns a service to a team |
| `POST`, `DELETE /api/v1/admin/teams/{team}/token` | issues and revokes the write token of a team |
| `GET /api/v1/admin/settings`, `PUT .../running`, `.../startup`, `.../database` | the settings of the broker |
| `GET`, `PUT /api/v1/admin/settings/retention` | the retention of the verification runs (see [Configuration](usage-configuration.md)) |
| `GET`, `POST /api/v1/admin/certificates`, `POST .../renew`, `POST .../upload`, `GET .../authority`, `POST .../reload` | the certificate: status, make, renew, upload, the authority file, reload |
| `PUT /api/v1/admin/services/{service}/versions/{version}/import` | imports a version of a service from a file |
| `PUT`, `DELETE /api/v1/admin/services/{service}/fault` | sets or clears the faulty state as an administrator |

## Other

- `GET /health`: the health check of the broker, without `/api/v1`. The container image checks the broker with its own `health` command.
- `GET /mcp` and `POST /mcp`: the MCP endpoint, see [MCP](usage-mcp.md).

The routes are described in the [architecture](architecture.md) and the [code](code.md) documents for the people who change the broker.
