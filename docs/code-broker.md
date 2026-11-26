# Code: broker

One binary, `contract_broker`, with two modes: the HTTP service and the administration commands. Design: [architecture of the broker](architecture-broker.md).

## Modules

| Module | Content |
|---|---|
| `app` | wiring: logging, shutdown signal, `serve`, `run` (the command line) |
| `config` | command line and environment settings (`clap`); the database URL is never printed |
| `model` | validated names (`ServiceName`, `Version`, `Environment`, `TeamName`, `ProviderName`) |
| `store` | the `Store` and `AdminStore` traits and their records; `store::postgres::PgStore` holds all SQL |
| `auth` | token generation (`cbt_` + 256 random bits), SHA-256 hash, `authorize` for every write |
| `definitions` | structural checks of uploaded documents |
| `resolve` | counterpart version: deployed in the environment, else latest published |
| `api` | REST routes under `/api/v1`, body limit, request timeout, request log |
| `web` | read-only HTML pages (askama templates in `templates/`) and their security headers |
| `admin` | team, grant and token commands |
| `error` | `ApiError` and its JSON form |

## Running

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database
contract_broker serve
```

The database tables are created or updated at start-up.

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080` |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. The broker speaks plain HTTP: put a TLS reverse proxy in front of it when it is reached over a network. Database statements are limited to 30 seconds.

## Administration

```sh
contract_broker admin team add payments-team
contract_broker admin team grant payments-team billing
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin team revoke payments-team billing
```

A team has one active token: to replace it, revoke it and issue a new one.

## REST API

Routes, bodies and error codes: [architecture of the broker](architecture-broker.md). Answers of the lists are objects (`services`, `versions`, `deployments`, `verifications`, `consumers`); a resolved definition is `{"service", "version", "source", "definition"}`. The verification list holds the latest 50 runs, the web page the latest 20.

## Main patterns

- Handlers are generic over `Store`; errors are `ApiError`, and a database error is logged but answered as a bare 500.
- A write checks, in this order: token (401), service name (422), grant (403), the other names, then reads and checks the body. The body of a refused request is never read.
- Every write is one transaction or one statement; a deployment is inserted from the version row, so it cannot point to a missing version.
- Names start with a letter or digit and hold only letters, digits, `.`, `_`, `-` (100 characters, versions 128). Maven versions with `+` are refused.
- A verification run may name a version that was never published (a build is verified before it is published).
