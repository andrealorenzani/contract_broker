# Architecture: start, database set-up and settings (0.2.0)

Business rules: [start and administration](business-start.md) (REQ-046 to REQ-052). Decisions: ADR-064 to ADR-073 and ADR-082 to ADR-085 (see the [index](architecture.md)). The launcher's certificate: [transport](architecture-transport.md).

## Launch

- One executable. With a command (`serve`, `admin`, `config`) it does only that. Without a command (a double click, or a run from a file manager) it starts the **launcher**: the broker serves its interface on `127.0.0.1:8080` over HTTPS and opens the default browser on the set-up page or the home page.
- The certificate is the one of the settings `[tls]` section when both paths are set; otherwise the launcher uses a local self-signed certificate, made at the first start and reused (ADR-082, ADR-083). The first visit shows the browser's warning about that certificate; the user accepts it once.
- The browser address carries a random launch token in its fragment (`#setup=...`), which the page script reads and keeps in memory. The console prints the same address, so the operator can open it by hand.
- The port is the settings value `server.listen`, default `127.0.0.1:8080`. A busy port stops the start with a message; nothing is chosen silently. The address is always a loopback address.
- Closing the console window (Windows), the terminal (macOS) or pressing Ctrl-C stops the broker.

## Platforms

| Platform | Double click | Note |
|---|---|---|
| Windows | runs the `.exe`; a console window stays open with the log | the console is how the command line keeps printing (ADR-066); SmartScreen may warn on the unsigned file (ADR-084) |
| macOS | a plain Unix executable opens Terminal (ADR-084) | no app bundle and no signing in 0.2.0; Gatekeeper may ask for a one-time allow (to verify on a Mac) |
| Linux | runs from the file manager or a terminal | no bundle planned |

Browser opening uses the `open` crate (MIT): `open` on macOS, `start` on Windows, `xdg-open` on Linux. If it fails, the console shows the address to open by hand.

## Database states

- **Connected**: the normal state. Start-up connects, applies the migrations and creates the first administrator (as in 0.1.0).
- **Not connected** (REQ-049): no database configured, or the configured one cannot be reached or migrated. The launcher keeps running (only the launcher; `serve` still refuses to start, ADR-067). Every page shows a warning; an anonymous visitor (not signed in) sees only that no database is connected, a signed-in user also the reason (REQ-048, ADR-085). Every API route except `GET /api/v1/status` and the set-up routes returns `503 no_database`, and so does every MCP call.
- The state is held by `store::Backend`: an optional store behind a tokio `RwLock` (PostgreSQL in 0.2.0; any 0.3.0 engine). Each trait method reads the current store or returns `StoreError::NoDatabase`.

## Database set-up (REQ-047, REQ-048)

- Fields: host, port (default 5432), database name, user, password (PostgreSQL). From 0.3.0 the fields depend on the chosen engine, with memory as one more choice, offered only on a loopback listener (ADR-091) ([database engines](architecture-storage.md)). The connection options are built field by field (`PgConnectOptions`), never by joining a URL string.
- Test: connect with a 5 s timeout and run `SELECT 1`. A failed test saves nothing (`422 database_unreachable`, the reason in words, never the password).
- Save: the settings file is written, then the migrations run, the first administrator is created if none exists, and the new store replaces the old one. Database settings take effect at once; no restart (ADR-068). This differs from the REQ-051 wording "next start": the product manager aligns REQ-051 at the next REFINE.
- The set-up routes need the launch token (header `X-Setup-Token`, ADR-070) and work only while no database is connected. Afterwards the database is changed on the settings page by an administrator (session, CSRF).
- A database given by `CONTRACTBROKER_DATABASE_URL` (environment or flag) overrides the file; the page then shows the field as set by the environment and refuses to change it (`409`).
- The banner on every page follows REQ-048 and ADR-085: an anonymous visitor sees only whether a database is connected (yes or no); a signed-in user sees the host, port, database name and user of the connection (never the password), or the warning with the reason. `GET /api/v1/status` follows the same split: anonymous `{"database":{"connected":false}}`; a signed-in user also gets the facts (and the reason when not connected). No secret in either.

## Settings file and precedence (REQ-051, REQ-052)

- File: `settings.toml` in the per-user configuration folder of the operating system (`directories` crate, MIT OR Apache-2.0; for example `~/.config/contract-broker/settings.toml` on Linux). `CONTRACTBROKER_SETTINGS` gives another path (also used by tests and containers).
- Sections: `[database]` (host, port, name, user, password), `[server]` (listen, body limit, pool size, request timeout), `[tls]` (certificate and key paths). Format TOML (`toml` crate, MIT OR Apache-2.0).
- Precedence, highest first: command-line flag, environment variable, settings file, built-in default. The configuration reads clap's value source so the file sits between environment and default (ADR-069).
- Writes are atomic: a temporary file in the same folder, then a rename. On Unix a newly created file has mode `0600`. On Windows the file takes the permissions of the user's profile folder.
- The password is write-only: no API, page or log returns it; the page shows "password set".
- A file that cannot be parsed stops the launcher with the file path and the line; the file is never silently replaced.

## Start-up settings in the interface (REQ-051)

- Editable on the settings page by an administrator: listen address, certificate and key paths, body limit, pool size, request timeout (the database is in the set-up section above).
- Each change is checked with the same start-up rules as at start (`transport::prepare`, limits) before it is saved. A bad value is refused, nothing is saved.
- Saved values take effect at the next start; the page says so. A value set by an environment variable is shown read-only with its source.
- The certificate and key paths are checked for existence and the key's permissions when saved.

## Command line (REQ-050)

- Existing: `admin team|token|user ...` (0.1.0).
- 0.6.1: `certificate` makes the local certificate and key of the HTTPS listener (REQ-146; options and defaults in [certificate](architecture-certificate.md)).
- New: `admin fault list`, `admin fault set <service>`, `admin fault clear <service>` (who = `operator`); `config show` (no secret); `config database set --host --port --name --user` with the password from standard input; `config database test`.
- `config` commands work without a database, except `test` and the `admin` commands, which need one (as today).

## Security points

- Database details: only a signed-in user sees the host, port, database name, user and the reason of a missing connection; an anonymous visitor sees yes or no (REQ-048, ADR-085).
- Launch token: random per launcher start; set-up routes need it, so another local account or a web page in the browser cannot point the broker at its own database (ADR-070).
- Host check in the launcher and in plain HTTP mode: a `Host` other than the listen address, `localhost` with the port or `[::1]` with the port gets `403 forbidden_host`, against DNS rebinding (ADR-071). HTTPS mode of `serve` is unchanged.
- Local certificate of the launcher: names of loopback only, in no trust store, key readable by the account only (ADR-083).
- Settings file: operator's account only where the system allows; the database password is on disk in clear (business decision, residual risk below).

## Non-functional targets (0.2.0, assumptions, not measured)

- Launcher without a database: address printed and browser opened within 3 s of start; local certificate made or reused within 1 s.
- Database test: 5 s timeout; test plus save plus connect within 10 s on the reference server.
- Atomic save: a crash during a save leaves the old file whole.
- No background task is added; idle memory grows by the settings and the launch token only.

## Components (Rust)

| Module | Role (0.2.0 additions) |
|---|---|
| `launcher` | the no-command mode: loads settings, starts or not the database, binds the loopback HTTPS listener (settings certificate or local certificate), generates the launch token, opens the browser |
| `settings` | the settings file (TOML), the precedence merge, the masked view, atomic writes, validation shared with the start-up checks |
| `config` | clap definitions only; flags and environment, no default values that would hide the file |
| `store::backend` | `Backend`: optional PostgreSQL store behind `RwLock`, implements `Broker` |
| `transport` | the loopback Host check (launcher and plain HTTP mode); the launcher's local certificate (`local_cert`) |
| `api::setup`, `api::status` | launch-token set-up routes; the status route (anonymous view: yes or no only, ADR-085) |
| `ui` | the set-up page; the banner on every page: yes or no for anonymous visitors, details and reason for signed-in users (ADR-085) |

## Tests (for feature coverage)

- `settings`: precedence (flag over environment over file over default), atomic write, mode `0600`, password never in a view, a bad file refused (`// covers: REQ-051, REQ-052`).
- `store::backend`: without a database every call is `NoDatabase`; API routes return 503; status returns not connected (REQ-049); the anonymous view of the banner and status is yes or no only, details for a signed-in user (REQ-048, ADR-085).
- `launcher` with an unreachable database: starts, warns, serves the set-up page over HTTPS; without the launch token the set-up route refuses (REQ-046, REQ-047, REQ-049).
- Launcher certificate and listener: HTTPS on loopback with TLS 1.3 only; local certificate names, mode `0600`, reuse and regeneration near expiry; no HSTS (REQ-046, REQ-044; details in [transport](architecture-transport.md)).
- Database test and save with a testcontainers PostgreSQL: wrong password refused and nothing saved; right one connects and creates the first administrator (REQ-047, REQ-048).
- Host check: `Host: evil.example` refused, `127.0.0.1:8080` and `localhost:8080` accepted (security).
- CLI: `config` commands and `admin fault` through the library, not the binary (REQ-050).
- Browser opening through a trait with a test double; the real opener is not exercised in tests.

## Known limitations

- macOS double click: a plain executable, Terminal opens; Gatekeeper may refuse the unsigned file on first run (ADR-084, to verify on a Mac). A signed app bundle waits for an Apple Developer membership.
- Windows keeps a console window while the broker runs; SmartScreen may warn on the unsigned file (ADR-084).
- The launcher's certificate: the browser warns on the first visit and again after each regeneration (yearly, or when the files are removed). Safari's behaviour with it is to verify on a Mac before release (ADR-082).
- The database password is stored in clear in the settings file (accepted; OS keyring later).
- The launcher is single-user: one launch per account at a time on the same port.
