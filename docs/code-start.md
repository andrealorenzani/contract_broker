# Code: start, settings, map and MCP

Design: [architecture](architecture.md). Broker modules: [code-broker.md](code-broker.md).

## Starting the broker

- Without a command (`src/launcher.rs`) the broker serves HTTPS on a loopback address (default `127.0.0.1:8080`) with its own certificate, kept in the `tls` folder next to the settings file, and opens the browser. It starts with or without a database. Without one the printed address carries a launch token (`#setup=...`) that the set-up page sends in the `X-Setup-Token` header. The browser is opened on `setup-open.html`, a private file next to the settings that redirects to that address, so the token is not on a command line; it is removed when the broker stops.
- `serve` needs a database and a certificate pair, and never makes a certificate; `certificate` makes one.
- On the plain listener and in the launcher the `Host` header must name the listener (`403 forbidden_host`); on the HTTPS listener of `serve` only `/mcp` is checked.

## Settings

- `src/settings.rs`: precedence is flag, environment variable, settings file, default. The file is chosen by `--settings-file`, `CONTRACTBROKER_SETTINGS` or the per-user configuration folder.
- The file is written atomically, readable by its owner only (Unix). It holds the database password in clear; no answer, page or log shows it.
- `src/control.rs` changes the database (test, create if missing, migrate, save, replace the store) and saves start-up settings.
- Command line: `config show`, `config database set|test` (`--engine`; password read from standard input), `admin fault list|set|clear`.

## Running without a database

`store::backend::Backend` is the store of the running broker. Disconnected, every API and MCP request answers `503 no_database`, except `GET /api/v1/status` and the set-up routes.

What a caller sees of the database is a `DatabaseView` (`src/store/mod.rs`), used by the page banner and by `GET /api/v1/status` (`Cache-Control: no-store`). Without a live session it only says whether a database is connected (`{"database":{"connected":true}}`); for a signed-in account it adds host, port, name and user, never the password, and the status also carries `setupRequired`. The reason why no database is connected can name the server, so it is never shown to anonymous callers. Sessions live in the database, so without one nobody is signed in: the reason is read in the log.

## Aliases, map and faults

- Migration `0003_map.sql` (PostgreSQL) adds the alias, the calls of each version and the faults.
- `src/map.rs` builds the map and the notifications without I/O: red for a direct caller of a faulty service, yellow for a service it calls.
- Routes: `GET /map`, `GET /faults`, `PUT /services/{s}/alias` (team token), `PUT|DELETE /services/{s}/fault` (team token), `PUT|DELETE /admin/services/{s}/fault` (writer or administrator).
- A mark has a `description` and a `severity`. `PUT` takes an optional JSON object with both (at most 8 KiB, unknown fields refused); MCP `set_fault` and `admin fault set --description --severity` take the same. One rule for all, `model.rs:FaultDetails::new`: at most 500 characters, no control character but new line and tab, `WARNING`, `HIGH` (default) or `CRITICAL`, else 422. An outage declaration marks with `HIGH` and no description; clearing removes both. The SQL engines add the two columns by a migration; the key-value records default them.
- Pages `/map` (SVG by `static/map.js`: one circle per team, filters by status, team and name, a click opens `/teams?service=<name>#service-<name>`), `/api` (table of APIs), `/teams` (team tree), `/apis/{service}/{api}` (endpoints with callers).

## MCP

`src/mcp.rs` serves `/mcp` (Streamable HTTP, stateless) with the tools `broker_map`, `broker_faults`, `declare_outage`, `set_fault` and `clear_fault`. `declare_outage` does what the REST outage route does (`api/map.rs:declare_outage`). The team token goes in the `Authorization` header; requests from another origin are refused.

## Example and publishing

- The four projects of `example/` are compiled by the CI job `example`. Their version is written in their POMs.
- Their POMs reach the broker over HTTPS at its default address (property `contractbroker.url`, overridable with `-D`) and name no certificate: the plugin reads `CONTRACTBROKER_CA_CERTIFICATE`. `scripts/example-run.sh` runs both pairs against a broker of its own.
- `java/pom.xml` has the profile `central`; the CI job `maven-central` runs it on `v*` tags only and needs the secrets `CENTRAL_USERNAME`, `CENTRAL_PASSWORD`, `GPG_PRIVATE_KEY` and `GPG_PASSPHRASE`.
