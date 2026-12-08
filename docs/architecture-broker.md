# Architecture: broker

The broker is one Rust binary (`contract_broker`) with two modes: `serve` (the HTTP service) and administration subcommands. The library (`src/lib.rs` and its modules) holds all logic; `src/main.rs` only wires it.

## Components

| Module | Role |
|---|---|
| `config` | settings from environment variables and command-line flags: database URL, listen address, TLS certificate and key paths (0.1.0), body limit, pool size, request timeout |
| `transport` | listener mode: HTTPS on the main listener (always, with a certificate and key), plus an optional plain listener on `127.0.0.1` only (0.6.1, ADR-169; see [listeners](architecture-listeners.md)); certificate loading; TLS accept loop; HSTS (0.1.0; the launcher's local certificate 0.2.0, [transport](architecture-transport.md)) |
| `model` | validated types: `ServiceName`, `Version`, `Environment`, `TeamName`, `ProviderName`, `Username`, `Role` (0.1.0); invalid input never reaches the store |
| `store` | `Store`, `AdminStore` and `AccountStore` traits (async) with a PostgreSQL implementation (`sqlx`, parameterised queries, embedded migrations); 0.3.0 adds MySQL, SQLite, the key-value engines and the memory store ([database engines](architecture-storage.md)) |
| `auth` | write tokens: reads the bearer token, hashes it, finds the token and its team, checks the revocation time and the owning team of the service (0.4.0) |
| `account` | password policy and hashing (0.1.0) |
| `session` | sign-in cookie, sessions, CSRF checks (0.1.0) |
| `rights` | pure function: which role may do what (0.1.0) |
| `api` | REST routes: reads (open), writes (token and scope checked before the store is called), accounts and administration (session) |
| `definitions` | structural checks of uploaded documents: OpenAPI 3.x JSON object (a Swagger 2.0 object is refused), client definition `schemaVersion` 1, size |
| `resolve` | counterpart resolution: deployed version in the environment, else the latest published version |
| `web` | HTML pages rendered with askama, read pages gated by session (0.1.0), login and configuration pages, no server-side data in scripts |
| `admin` | command-line administration, calling the same stores; `app::run` takes the input as a reader (standard input in `main`), so tests need no process |
| `launcher`, `settings`, `store::backend` (0.2.0) | no-command launcher on loopback over HTTPS (local certificate), opens the browser; TOML settings file under environment; optional database behind a lock (503 when absent) ([start](architecture-start.md)) |
| `map`, `mcp` (0.2.0) | interaction map and notifications as a pure function; MCP endpoint over `rmcp` ([map](architecture-map.md)) |

Detail: [accounts and sign-in](architecture-accounts.md), [configuration page and administration API](architecture-config-page.md), [transport and TLS](architecture-transport.md), [container image](architecture-container.md).

## Data flow of a write

1. `auth` hashes the bearer token (SHA-256); token, team in one query; a missing, unknown or revoked token gives 401, before the body is read. (Session writes: see [configuration page](architecture-config-page.md).)
2. `model` validates the path names; `auth` checks that the service is owned by the token team; otherwise 403 (REQ-031, REQ-072).
3. The handler reads the body up to the body limit (10 MiB default); a larger body gives 413. Only authenticated writes buffer a body (ADR-038).
4. `definitions` checks the document shape; the store writes the version row and a `publications` row in one transaction (REQ-008).
5. The response is 204 (or 201 for a new verification run).

## Data model (PostgreSQL, migrations embedded in the binary)

- `teams(id, name unique, removed_at null)`, `services.team_id` (0.4.0): the owner of the service (REQ-072); the grant table `team_services` is dropped (ADR-102). `removed_at` set by a soft removal (ADR-051).
- `api_tokens(id, team_id, token_hash unique, created_at, revoked_at null)`: no clear token is stored (REQ-004). One active token per team: partial unique index `api_tokens_active` on `team_id` where `revoked_at` is null (ADR-036).
- `services(name primary key, created_at)`.
- `service_versions(service, version, seq bigserial, created_at, endpoints jsonb null, clients jsonb null, endpoints_at, clients_at)`: primary key (service, version); `seq` is the insertion order (ADR-039). `created_at` is the first publication and orders "latest published"; re-publishing replaces `endpoints` or `clients` (last publish wins, REQ-008).
- `external_swaggers(service, version, provider, document jsonb, updated_at)`: primary key (service, version, provider) (REQ-009).
- `publications(id, service, version, kind, provider null, token_id, published_at)`: one row per publish, `kind` in `endpoints`, `clients`, `external_swagger` (REQ-008 publish time, REQ-004 who wrote).
- `deployments(service, environment, version, deployed_at, token_id)`: primary key (service, environment); a new deployment replaces the row (REQ-003); `token_id` is the token that deployed (ADR-039). The version must already exist for the service.
- `verification_runs(id, service, version, environment, outcome, created_at, token_id)` and `verification_findings(id, run_id, check, status, consumer, provider, call, counterpart_version, message)`: `status` in `fail`, `warn`, `pass`; findings in mode `ignore` are not sent (REQ-026).
- 0.1.0, `users`, `sessions` (migration `0002_accounts.sql`): see [accounts](architecture-accounts.md).
- 0.3.0: migration `0004` per SQL engine adds `service_calls.severity` and `details` and the table `fault_events`; key-value engines keep the same records as collections ([database engines](architecture-storage.md), [history](architecture-history.md)). 0.4.0: owner migrations PostgreSQL `0005_owners`, MySQL and SQLite `0002_owners` (departure from the planned `0004`, ADR-119); the archive table of removed teams' broken contracts (ADR-116) in `0006_archive` (PostgreSQL) and `0003_archive` (MySQL, SQLite), see [removal](architecture-removal.md).

Indexes: the primary keys above, `api_tokens(token_hash)` unique, `api_tokens_active` (one active token per team), `deployments(service)`, `verification_runs(service, created_at)`, `sessions(user_id)`.

## REST API (JSON, base path `/api/v1`)

Writes with a team token need `Authorization: Bearer <token>` and a service owned by the token team (REQ-004, REQ-031, REQ-072). Account and administration routes use the session cookie: [configuration page](architecture-config-page.md).

- `PUT /services/{service}/versions/{version}/endpoints`: body OpenAPI 3.x JSON (REQ-001). 204.
- `PUT /services/{service}/versions/{version}/clients`: body client definition, `schemaVersion` 1 (REQ-002). 204.
- `PUT /services/{service}/versions/{version}/external/{provider}/swagger`: body OpenAPI 3.x JSON (REQ-009), sent by the plugin after it reads and converts the file (JSON or YAML; Swagger 2.0 converted to OpenAPI 3.x). 204. The file belongs to the consuming service.
- `PUT /services/{service}/environments/{environment}/deployment`: body `{"version": "..."}` (REQ-003). 204.
- `POST /services/{service}/versions/{version}/verifications`: body a run with its findings (REQ-026). 201.

Reads (no token, no account; REQ-006, the plugin and pipelines depend on them):

- `GET /services`, `GET /services/{service}/versions`.
- `GET /services/{service}/versions/{version}/endpoints` and `/clients`.
- `GET /services/{service}/deployments`, `GET /services/{service}/verifications`.
- `GET /services/{provider}/consumers?environment=E`: for each consumer that has a client definition calling the provider, the client definition of the consumer version deployed to E, else its latest version (REQ-020, REQ-022).
- `GET /services/{service}/endpoints/resolve?environment=E`: the endpoint definition of the service version deployed to E, else its latest version, with `version` and `source` (`deployed` or `latest`) (REQ-021, REQ-022).
- `GET /services/{consumer}/versions/{version}/external/{provider}/swagger` (REQ-019).

Errors: JSON `{"error": "<code>", "message": "<text>"}`. 401 for a missing, unknown or revoked token; 403 for a valid token out of scope; 404 unknown service, version or environment; 413 body too large; 422 invalid name or document (a Swagger 2.0 document is refused: the plugin converts it before the upload).

Path names are the models of `model`; the same names are used in the web page URLs.

From 1.2.0 the four lists of services, versions, deployments and verifications take `page` and `size` and state the total in `X-Total-Count` ([paging](architecture-paging.md), ADR-226).

## Web pages (REQ-007)

Server-rendered HTML with askama. Read pages: service list (`/`), one service (`/services/{service}`: versions, who calls it, what it calls, deployments per environment, latest verification results). From 0.1.0 they need a session of role reader, writer or admin (see [configuration page](architecture-config-page.md)). Login (`/login`) and configuration (`/config`) pages use one script file, `static/app.js`; the read pages use none. Every page carries a strict Content-Security-Policy and `X-Content-Type-Options: nosniff`. Escaping is the askama default.

## Administration (command line, kept)

- `contract_broker admin team add|remove <...>` (`team revoke` removed, ADR-119); `contract_broker admin service assign <service> <team>` (ADR-114).
- `contract_broker admin token issue <team>`: prints the token once; the broker keeps the hash only. `admin token revoke <id>`: sets `revoked_at`; the next request with that token is refused (REQ-030). `admin token list`: id, team, created and revoked times, never the token.
- `contract_broker admin user list|role|enable|disable|set-password`: operator recovery of accounts; `set-password` reads the password from standard input.

The command line needs a shell on the broker host and the database URL.

## Non-functional points of the broker

- Stateless process: all state in PostgreSQL, so several instances can run behind one database (not tested in 0.0.1 or 0.1.0). The initial administrator is created under an advisory lock.
- Connection pool with a fixed maximum (default 10) and a statement timeout.
- Migrations run at start-up in one transaction each; a failed migration stops the start.
- Logs (`tracing`) carry method, path, status, duration and, for administration, the acting account and the change; never a token, a session, a password or a document body.
- Transport: HTTPS served by the broker itself when given a certificate and key (TLS 1.3 only); without them the broker does not start (0.6.1, ADR-170); plain HTTP only on `127.0.0.1`, as an opt-in listener (see [listeners](architecture-listeners.md)); the launcher (no command) always serves HTTPS on loopback, with its local certificate when none is configured (0.2.0) (see [transport](architecture-transport.md)).
- Container image: see [container image](architecture-container.md).

## Decisions

- **Rust, axum, tokio, sqlx**: required by the project's language; axum is tokio-native with tower middleware; sqlx is async, checks SQL without a database at build time (runtime queries), and embeds migrations. Alternatives: actix-web (own runtime), diesel (synchronous), tokio-postgres (no migrations, more hand-written code).
- **Runtime SQL, no compile-time checked queries**: the build and the CI do not need a database to compile. Alternative: compile-time checked macros, which need a live database or offline data.
- **Token = random 256-bit value, SHA-256 hash stored**: a high-entropy token does not need a slow hash; lookup by hash is indexed (ADR-005).
- **Administration by command line on the host, plus the session-protected administration API from 0.1.0** (ADR-006, ADR-046): the API serves the configuration page; the command line stays for operators.
- **Revocation checked on every request**: a revoked token is refused at once (REQ-030), with no cache.
- **One active token per team** (ADR-036): the database refuses a second active token for the same team; replacing it happens in one transaction (ADR-052).
- **Body limit applied in the handler, after the token or session check** (ADR-038, ADR-056): an unauthenticated request never costs body memory and gets 401 before any 413.
- **Latest published version = the version with the earliest first publication, most recent first**: re-publishing does not reorder versions, so "latest" is stable. Alternative: semantic version order (not all teams use semver).
- **Deployment must reference a published version**: avoids a deployment that points to nothing.
- **External Swagger stored per consuming service, version and provider** (product owner's answer, REQ-009; REQ-031 needs a service as the scope). Refused alternatives: per provider writable by any team (breaks REQ-031); per provider writable by one owner team (needs an admin setting).
- **Web page without JavaScript for the read pages** (ADR-014): smaller attack surface and no build chain; the configuration page uses one small script (ADR-045).
