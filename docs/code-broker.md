# Code: broker

One binary, `contract_broker`, with two modes: the HTTP service and the administration commands. Design: [architecture of the broker](architecture-broker.md).

## Modules

| Module | Content |
|---|---|
| `app` | wiring: logging, shutdown signal, `bootstrap` (first administrator), `serve`, `run` (the command line) |
| `config` | command line and environment settings (`clap`), `RuntimeSettings` shown on the page; the database URL is never printed |
| `transport` | listener mode, certificate and key loading, TLS 1.3 accept loop, connection bounds, HSTS |
| `model` | validated names (`ServiceName`, `Version`, `Environment`, `TeamName`, `ProviderName`, `Username`) and `Role` |
| `store` | the `Store`, `AdminStore` and `AccountStore` traits (together: `Broker`) and their records; `store::postgres` holds all SQL (`accounts.rs`: users and sessions) |
| `auth` | write token generation (`cbt_` + 256 random bits), SHA-256 hash, `authorize` for every token write |
| `account` | password policy, Argon2id hashing (at most 4 at a time), the initial account |
| `session` | session cookie, CSRF token and origin checks, expiry, forced password change, right check |
| `rights` | `allows(role, right)`, the only place where roles get rights |
| `definitions` | structural checks of uploaded documents |
| `resolve` | counterpart version: deployed in the environment, else latest published |
| `api` | REST routes under `/api/v1`, body limits, request timeout, request log; `api::account` (registration, session, own password), `api::admin` (configuration) |
| `web` | read-only data pages (askama), who may see them, security headers |
| `ui` | sign-in and configuration pages and the embedded `static/app.js` and `static/style.css` |
| `admin` | command-line administration of teams, grants, tokens and accounts |
| `error` | `ApiError` and its JSON form |

## Running

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database
contract_broker serve                                   # plain HTTP on 127.0.0.1:8080
contract_broker serve --listen 0.0.0.0:8443 --tls-cert tls.crt --tls-key tls.key
```

The database tables are created or updated at start-up.

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080`; an IP address and a port, host names are refused |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | none; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | none; PEM private key, on Unix not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## Transport

- With a certificate and key the broker serves HTTPS only (TLS 1.3, HTTP/1.1), on any address. They are read once: a new certificate needs a restart.
- Without them it serves plain HTTP on a loopback address only and refuses to start on any other, before it contacts the database. One of the two alone is refused.
- Bounds: 10 s for the TLS handshake, 30 s for the headers of a request (also on an idle kept connection), 1024 connections, 10 s to finish open requests when stopping.

## Container

```sh
docker build -t contract_broker .
docker run -p 8443:8443 -v "$PWD/tls:/run/contract-broker/tls:ro" \
  -e CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database contract_broker
```

The mounted directory holds `tls.crt` and `tls.key`; the key must belong to user 65532 with mode `0400`. Without them the container stops. Releases publish the image as `ghcr.io/andrealorenzani/contract_broker` with the version and `latest` tags (`linux/amd64`).

## Accounts

On a database without an administrator the service creates `admin` with the password `password`; it must be changed at the first sign-in, before anything else. Sign in at `/login`; `/config` holds the account, and by role the teams, users and settings. Roles: `untrusted` (every new registration), `reader`, `writer`, `admin`. Passwords have at least 12 characters. A session ends after 30 minutes unused or 12 hours. The session cookie is always `Secure`.

## Administration

The configuration page and these commands act on the same data. The commands need the database URL.

```sh
contract_broker admin team add payments-team
contract_broker admin team grant payments-team billing
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin team revoke payments-team billing
contract_broker admin team remove payments-team      # the name stays reserved
contract_broker admin user list
contract_broker admin user role ada admin
contract_broker admin user disable ada               # or: enable
printf '%s\n' "$TEMPORARY" | contract_broker admin user set-password ada
```

A team has one active token. The page replaces it in one step; on the command line revoke it, then issue a new one. `set-password` reads the first line of standard input (it does not hide typing) and sets a temporary password. The last enabled administrator cannot be demoted or disabled.

## REST API

Contract routes, bodies and error codes: [architecture of the broker](architecture-broker.md). Account and administration routes: [configuration page](architecture-config-page.md). Answers of the lists are objects (`services`, `versions`, `deployments`, `verifications`, `consumers`, `users`, `teams`, `settings`); a resolved definition is `{"service", "version", "source", "definition"}`. The verification list holds the latest 50 runs, the web page the latest 20.

Scripts that use the session routes send `Content-Type: application/json` on every write (sign-in, registration and `DELETE` included), and, once signed in, the cookie and `X-CSRF-Token`:

```sh
curl -c jar -H 'Content-Type: application/json' https://broker:8443/api/v1/session \
  -d '{"username":"ada","password":"..."}'          # answers with "csrf_token"
curl -b jar -H 'Content-Type: application/json' -H "X-CSRF-Token: $TOKEN" \
  -X POST https://broker:8443/api/v1/admin/teams/payments-team/token
```

## Main patterns

- Handlers are generic over the store traits; errors are `ApiError`, and an internal error is logged but answered as a bare 500.
- A token write checks, in this order: token (401), service name (422), grant (403), the other names, then reads and checks the body. The body of a refused request is never read.
- A session write checks: session (401), CSRF (403), forced password change (403), right (403), then reads the body (4 KiB for account routes, 16 KiB for administration).
- Secrets: tokens and session values are stored as SHA-256 digests, passwords as Argon2id hashes; types that hold them have no `Debug`; logs name the actor and the target only.
- Every write is one transaction or one statement. Changes that must not race (last administrator, team removal and tokens, a new session against a password reset) lock the rows they depend on.
- Names start with a letter or digit and hold only letters, digits, `.`, `_`, `-` (100 characters, versions 128, usernames 3 to 64, lower case). Maven versions with `+` are refused.
- A verification run may name a version that was never published (a build is verified before it is published).
