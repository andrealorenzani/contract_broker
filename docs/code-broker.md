# Code: broker

One binary, `contract_broker`, with two modes: the HTTP service and the administration commands. Design: [architecture of the broker](architecture-broker.md).

## Modules

| Module | Content |
|---|---|
| `app` | wiring: logging, shutdown signal, `bootstrap` (first administrator), `serve`, `run` (the command line) |
| `config` | command line and environment settings (`clap`), `RuntimeSettings` shown on the page; the database URL is never printed |
| `transport` | listener mode, certificate and key loading, TLS 1.3 accept loop, connection bounds, HSTS, the plain-HTTP rule (`127.0.0.1` only, other peers closed); `transport::issue` is the `certificate` command and `transport::local_cert` the certificate generator |
| `model` | validated names (`ServiceName`, `Version`, `Environment`, `TeamName`, `ProviderName`, `Username`) and `Role` |
| `store` | the storage traits (together: `Broker`) and one implementation per database engine: [code-storage.md](code-storage.md) |
| `auth` | write token generation (`cbt_` + 256 random bits), SHA-256 hash, `registrant` (registration) and `authorize` (early refusal of a write by a non-owner; the store decides) |
| `account` | password policy, Argon2id hashing (at most 4 at a time), the initial account |
| `session` | session cookie, CSRF token and origin checks, expiry, forced password change, right check |
| `rights` | `allows(role, right)`, the only place where roles get rights |
| `definitions` | structural checks of uploaded documents |
| `resolve` | counterpart version: deployed in the environment, else latest published |
| `api` | REST routes under `/api/v1`, body limits, request timeout, request log; `api::account` (registration, session, own password), `api::admin` (configuration), `api::teams` (service registration, team reads), `api::endpoints` (endpoint list with filters, for tools; the API page is `navigation`) |
| `navigation` | pure (REQ-215 to REQ-217): the APIs of a service (operation tags), their endpoints and callers, the team tree, the API table rows, the time an API changed, path template matching (port of the Java `PathTemplate`) |
| `web` | server-rendered pages (home, `web::service` for the service page, `web::navigation` for the team tree, the API table rows and the endpoint list, history), the top menu and the side menus (`Menu`, `Area`), and who may open a page (`require`) |
| `ui` | pages with a script (sign-in, account, set-up, configuration areas, map, API, API reference) and the embedded `static/*.js` and `static/style.css` |
| `admin` | command-line administration of teams, tokens, services, accounts and faulty services |
| `error` | `ApiError` and its JSON form |
| `settings`, `control`, `launcher` | the settings file and its sources, the set-up and settings changes while running, the double-click start: [start and settings](code-start.md) |
| `map`, `mcp` | the interaction map, faulty services and their impact; the MCP endpoint |
| `health`, `throttle`, `splash` | `/health` and the `health` command; sign-in and registration limits; the splash screen |
| `verification` | the pairs of a verification run and the test badge of a service (pure) |
| `retention` | the retention policy checks and the hourly deletion pass: [storage](code-storage.md) |
| `document`, `swagger` | the text of an imported file (JSON or YAML, with limits) and Swagger 2.0 to OpenAPI 3 (pure); used by `api::import` |

## Running

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database  # or mysql://, sqlite:, redis://
contract_broker certificate                             # broker.crt and broker.key in the settings `tls` folder
contract_broker serve                                   # HTTPS on 127.0.0.1:8080 with that pair
contract_broker serve --listen 0.0.0.0:8443 --tls-cert tls.crt --tls-key tls.key
contract_broker serve --tls-cert tls.crt --tls-key tls.key --http-listen 127.0.0.1:8081   # plus plain HTTP on this machine
```

The database tables are created or updated at start-up. Log lines are coloured only when standard error is a terminal.

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080`; an IP address and a port, host names are refused |
| `--http-listen` | `CONTRACTBROKER_HTTP_LISTEN` | none (off); plain HTTP, `127.0.0.1` with a port only; anything else stops the start |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | `tls/broker.crt` next to the settings file when both default server files exist; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | `tls/broker.key` likewise; PEM private key, on Unix not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## Transport

- The main listener serves HTTPS only (TLS 1.3, HTTP/1.1), every route, on any address. No pair stops the start (`TransportError::NoPair` names `broker.crt`, `broker.key` and `contract_broker certificate`); one of the two alone is refused; a certificate past its end stops the start (`Certificates::check_start`, names `certificate --force`). The default pair is resolved by `Context::use_default_pair` (flag, environment and file win). A renewed certificate is read again from the configuration page ([certificates](code-security.md)).
- `--http-listen` is an optional plain listener (`Mode::Plain`). `check_plain_address` accepts the IPv4 address `127.0.0.1` only (any port): not `localhost`, `::1`, `127.0.0.2`, wildcards, `::ffff:127.0.0.1` or a network address. It is checked in `serve` (also for an old value of the settings file), in `settings::apply` and again in `serve_with`. It must differ from the main address.
- A plain connection from a non-loopback peer is closed at accept, before any byte is read (`admits_plain`); the `Host` header must name the listener (`403 forbidden_host`). The session cookie is always `Secure`; HSTS is sent on HTTPS only.
- On the HTTPS listener the same `Host` rule applies to `/mcp` only (`transport::Checked::Mcp`): the listener address, loopback on its port, or an accepted host name. A broker bound to `0.0.0.0` therefore needs the name or address that MCP clients use in the accepted host names. The other routes answer to any name there.
- The memory store is refused when the main listener is not loopback.
- Bounds: 10 s for the TLS handshake, 30 s for the headers of a request (also on an idle kept connection), 1024 connections, 10 s to finish open requests when stopping.

## The certificate command

`contract_broker certificate [--name N]... [--days D] [--ca P] [--ca-key P] [--certificate P] [--key P] [--force]` (`src/transport/issue.rs`, arguments `config::CertificateArgs`). It makes four files, by default in the `tls` folder of the settings (created `0700`): `ca.crt` and `ca.key` (the authority, trusted by clients, never read by `serve`) and `broker.crt` and `broker.key` (the server pair `serve` loads). Rules: names are DNS names (labels 1 to 63 of letters, digits and `-`, no leading or trailing `-`, at most 253 characters) or IP addresses, at most 20, default `localhost` and `127.0.0.1`, for the server certificate only; days 1 to 825 (default 365) for the server certificate, the authority has 3650 (`AUTHORITY_DAYS`); any existing file of the four is refused unless `--force`; keys are created new with mode `0600` (Unix) before any byte; the files written by a failed run are removed; the report names paths, names, both end dates and `authority: kept` or `authority: new ... clients must take the new ca certificate`, never a key.

The server file `broker.crt` holds the server certificate followed by its authority (REQ-212), so a client that trusts only `ca.crt` builds the path from what the server sends; `transport::chain` tells whether a file ends in a self-issued certificate (`assess`, shown as complete or incomplete on the page) and checks an upload (`check_upload`: the key loads and matches, nothing has ended, at most 64 KiB a field). `issue::upload` writes the new pair beside its place, renames it, reloads it, and puts the previous files back when the reload fails.

`--force` replaces the server pair. The authority is kept while its key loads and it stays valid beyond the new server end and for more than 30 days; otherwise it is issued again with the same key and name (clients take the new `ca.crt`), and without a usable key a new authority is made (`write_set`). The configuration page calls `write_set` (make) and `renew` (refused without the authority and its key; keeps the current names). Every file is written beside its place and then renamed.

Certificates (`transport::local_cert`, rcgen, ECDSA P-256 PKCS#8, serial 16 random bytes, positive): `generate_authority` (CA critical, key usages certificate and CRL signing, no names, CN `contract_broker local CA`), `generate_signed(spec, authority_key_pem)` (not a CA, digital signature, server authentication, exactly the SANs, CN the first name, signed with the authority key; the issuer is rebuilt from the fixed authority name and usages, so the authority certificate is never parsed back) and `generate` (self-signed non-CA, the launcher's `ensure`). Finding that led to the split: rustls (webpki) refuses a CA certificate as the server's own (`CaUsedAsEndEntity`); with the split a rustls client that trusts `ca.crt` verifies the name for real (`tests/broker/certificate.rs`), and the JDK trusts `ca.crt` for the signed server certificate (`TrustedCertificatesTest`).

## Health

`GET /health` (no sign-in) answers `200 ok` when the store can be read within 5 s, else `503 unavailable`. `contract_broker health` asks it on this machine from the listen address and certificate of the settings; over HTTPS it accepts exactly the configured certificate (the first of the file). Code: `src/health.rs`.

## Container

```sh
docker build -t contract_broker .
docker run -p 8443:8443 -v "$PWD/tls:/run/contract-broker/tls:ro" \
  -e CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database contract_broker
```

Both base images are pinned by digest, and the image has a health check (`contract_broker health`). A certificate renewed on disk but not yet reloaded makes the check fail. The mounted directory holds `tls.crt` and `tls.key`; the key must belong to user 65532 with mode `0400`. The image has no plain HTTP setting; without the mounted files it stops at start-up. Releases publish the image as `ghcr.io/andrealorenzani/contract_broker` with the version and `latest` tags (`linux/amd64`).

## Accounts

On a database without an administrator the service creates `admin` with the password `password`; it must be changed at the first sign-in, before anything else. Sign in at `/login`; `/account` (the user name in the menu) holds the account; `/config` has, by role, the sections Teams, Users, Running settings, Database and Start-up settings. Roles: `untrusted` (every new registration), `reader`, `writer`, `admin`. Passwords have at least 12 characters. A session ends after 30 minutes unused or 12 hours. The session cookie is always `Secure`.

## Administration

The configuration page and these commands act on the same data. The commands need the database URL.

```sh
contract_broker admin team add payments-team
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin service assign billing payments-team
contract_broker admin team remove payments-team      # deletes its services; the name stays reserved
contract_broker admin user list
printf '%s\n' "$TEMPORARY" | contract_broker admin user add ada reader
contract_broker admin user role ada admin
contract_broker admin user disable ada               # or: enable
printf '%s\n' "$TEMPORARY" | contract_broker admin user set-password ada
```

A team writes only the services it owns; a service gets its owner by registration (`PUT /api/v1/services/{service}/registration` with the team token, which the plugin does). A writer or an administrator removes a team (the page asks for its name typed again): its services are deleted with everything stored for them, and its token is revoked; the outage and broken-contract histories are kept. An administrator gives a service to another team in the team tree (`/teams`, a form in the microservice row) or with `admin service assign`. A team has one active token. The page replaces it in one step; on the command line revoke it, then issue a new one. `user add` and `set-password` ask for the password without showing it when standard input is a terminal, else read its first line, and set a temporary password. The last enabled administrator cannot be demoted or disabled.

## REST API

Contract routes, bodies and error codes: [architecture of the broker](architecture-broker.md). Account and administration routes: [configuration page](architecture-config-page.md). Answers of the lists are objects (`services`, `versions`, `deployments`, `verifications`, `consumers`, `users`, `teams`, `settings`, `endpoints`); a resolved definition is `{"service", "version", "source", "definition"}`. The verification list holds the latest 50 runs; the service page shows the latest 5.

The lists of services, versions, deployments and verifications take `page` and `size` (`size` 1 to 500, 100 by default); a paged answer carries `X-Total-Count`, and without the two parameters the answer is as before. The user and team lists of the configuration page take `page`, with 100 a page.

Further routes (paths under `/api/v1`):

| Route | Who | Answer |
|---|---|---|
| `PUT /services/{service}/registration`, body `{}` or `{"alias":"..."}` | team token | 201 registered, 204 already yours, 403 another team's, 409 name or alias taken |
| `GET /teams`, `GET /teams/{team}` | open | teams with their services |
| `GET /endpoints?service&team&method&path&version&apiVersion` | open | at most 1000 endpoints and `truncated`; latest version unless one is given; `apiVersion` is `v<digits>` or `unversioned` |
| `POST /admin/users` | administrator | 201, the password is temporary |
| `PUT /admin/settings/running`, `.../startup` | administrator | 204, saved to the settings file |
| `GET\|PUT /admin/settings/retention`, body `{"enabled","runMonths","runLimit","historyMonths"}` | administrator | the policy (off by default; 1 to 120 months, 1 to 10000 runs) |
| `PUT /admin/services/{service}/versions/{version}/import`, body `{"format":"json"\|"yaml","document":"..."}` | writer, administrator | 200 `{"service","version","notes"}`; 422 not a definition; 413 too large |
| `PUT /admin/services/{service}/team`, body `{"team":"..."}` | administrator | 204; 404 unknown service, unknown or removed team |
| `DELETE /admin/teams/{team}` | writer, administrator | 204, the team and its services are removed |
| `GET\|POST /admin/certificates`, `POST .../renew`, `POST .../upload`, `GET .../authority`, `POST .../reload` | administrator | the certificate set ([certificates](code-security.md)); a new set needs at least one name, and takes optional `organization`, `unit`, `country`, `state`, `city`; the upload takes `{"certificate","key","chain"?}` as PEM text and is refused (403) on the plain listener |

Scripts that use the session routes send `Content-Type: application/json` on every write (sign-in, registration and `DELETE` included), and, once signed in, the cookie and `X-CSRF-Token`:

```sh
curl -c jar -H 'Content-Type: application/json' https://broker:8443/api/v1/session \
  -d '{"username":"ada","password":"..."}'          # answers with "csrf_token"
curl -b jar -H 'Content-Type: application/json' -H "X-CSRF-Token: $TOKEN" \
  -X POST https://broker:8443/api/v1/admin/teams/payments-team/token
```

## Main patterns

- Handlers are generic over the store traits; errors are `ApiError`, and an internal error is logged but answered as a bare 500.
- A token write checks, in this order: token (401), service name (422), the service is registered (404) and owned by the team (403), the other names, then reads and checks the body. The body of a refused request is never read.
- A session write checks: session (401), CSRF (403), forced password change (403), right (403), then reads the body (4 KiB for account routes, 16 KiB for administration).
- Secrets: tokens and session values are stored as SHA-256 digests, passwords as Argon2id hashes; types that hold them have no `Debug`; logs name the actor and the target only.
- A write to a service made with a team token is checked and made in one step by the store: token active, team not removed, team owns the service. Nothing lands after a removal or a reassignment ([how](code-storage.md)).
- Other changes that must not race (last administrator, tokens, a new session against a password reset) lock the rows they depend on.
- Names start with a letter or digit and hold only letters, digits, `.`, `_`, `-` (100 characters, versions 128, usernames 3 to 64, lower case). Maven versions with `+` are refused.
- A verification run may name a version that was never published (a build is verified before it is published).
- An imported file is at most 10 MiB; YAML tags and a document of more than 1,000,000 values (aliases expanded) are refused (`document::parse`); a Swagger 2.0 file is converted by `swagger::convert`, which gives the result of the plugin's converter on the shared fixtures (`tests/fixtures/swagger2/`, checked by a Rust and a Java test) and refuses by name what it does not handle. Writers and administrators import, for any service (accounts belong to no team).
- A document is accepted only if it can be read back: at most 127 arrays and objects inside one another, also inside a `$serde_json::private::RawValue` object, which the parser expands; no U+0000 (`definitions::parse`).
