# Code: database engines, outages and history

Design: [engines](architecture-storage.md), [outages](architecture-outage.md), [history](architecture-history.md). Broker modules: [code-broker.md](code-broker.md).

## Engines

| Module | Content |
|---|---|
| `store/mod.rs`, `accounts.rs`, `map.rs`, `history.rs` | the traits `Store`, `AdminStore`, `AccountStore`, `MapStore`, `HistoryStore` (together `Broker`) and their records |
| `store/engine.rs` | `AnyStore`: the store of the chosen engine; it only forwards |
| `store/backend.rs` | the replaceable store of the running broker, empty without a database |
| `store/provision.rs` | `open` (connect, create the missing database, prepare it) and `test`; TLS rule; secrets removed from errors |
| `store/postgres/` | PostgreSQL |
| `store/mysql.rs`, `store/sqlite.rs`, `store/sql_common.rs` | MySQL and SQLite: one body of statements included in both; each file holds its dialect constants and connection |
| `store/kv/` | key-value engines: `store.rs` implements the traits once over `KvBackend` (`memory.rs`, `redis.rs`, `dynamodb.rs`, `cassandra.rs`) |
| `settings/database.rs` | `DatabaseSettings` (engine and fields), validation, the settings file form, database addresses |

Migrations are embedded, one folder per SQL engine (`migrations/postgres`, `mysql`, `sqlite`). A released migration is never edited.

## Key-value rules

- Aggregates changed by one compare-and-set keep the rules without transactions: `meta/teams` (one active token per team), `meta/accounts` (users and sessions, last administrator), `meta/names` (unique names and aliases).
- `services/<name>` holds versions and deployments. A document is written first under a new identifier; the compare-and-set of the service record makes it visible.
- Values from 300,000 bytes are split into chunks (DynamoDB item limit).

## Settings and addresses

```toml
[database]
engine = "mysql"

[database.mysql]
host = "db"
name = "contracts"
user = "broker"
password = "..."
```

A 0.2.0 file (the fields directly in `[database]`) is read as PostgreSQL. `CONTRACTBROKER_DATABASE_URL` accepts `postgres://`, `mysql://`, `sqlite:` and `redis://`/`rediss://` (key namespace `contract_broker`); Every connection to another machine uses TLS with a verified certificate, however the database is given.

| Address from a flag or the environment | Host on another machine, no opt-out |
|---|---|
| `postgres://`, `mysql://` | verified TLS with name check is forced, whatever `sslmode`/`ssl-mode` says; a private CA is given with `sslrootcert`/`ssl-ca` |
| `redis://` | refused: use `rediss://` |
| `rediss://...#insecure` | refused |
| `sqlite:` | a local file |

The opt-out for addresses is `--database-allow-unencrypted` or `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true` (only `true` or `false`); the address is then used as written. It does not apply to the fields of the set-up form or the file, which have `allow_unencrypted`. Loopback hosts and Unix sockets need no TLS. DynamoDB also refuses plain HTTP to another machine when the AWS environment or profile names the endpoint, unless `allow_unencrypted` is set.

Upgrading: an address of another machine whose server offers no TLS, or a certificate the system does not trust, no longer connects without the opt-out.

Command line: `config database set --engine <engine> ...`; the password, when the engine has one, is read from standard input. DynamoDB takes its credentials from the AWS default chain only. The memory store works only on a loopback listener, and has nothing for `admin` commands.

## Outages and history

- `POST /api/v1/services/{service}/outage` (`api/map.rs`) uses the pure function `map::affected`, then `declare_outage` sets the mark and records the event.
- Every set or clear of a mark takes an `Actor` and is recorded by the store itself, whichever route was used (REST, page, MCP, command line).
- `GET /api/v1/history/outages` and `/history/broken-contracts` (`api/history.rs`; `service`, `limit` up to 500, `before`), page `/history`. Broken contracts are the stored failed runs, not a copy.
- Severity: `@ContractProvider(severity = ...)` is read with the provider name by the plugin and sent as `calls[].severity`; PostgreSQL rows of older publications are rebuilt at start-up.

## Tests

`tests/store_conformance/` runs one body of behaviour on every engine; it needs Docker (PostgreSQL, MySQL, Redis, Cassandra, DynamoDB Local containers, removed at the end).
