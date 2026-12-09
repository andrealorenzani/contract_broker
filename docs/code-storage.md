# Code: database engines, outages and history

Design: [engines](architecture-storage.md), [outages](architecture-outage.md), [history](architecture-history.md). Broker modules: [code-broker.md](code-broker.md).

## Engines

| Module | Content |
|---|---|
| `store/mod.rs`, `accounts.rs`, `map.rs`, `history.rs`, `security.rs`, `retention.rs` | the traits `Store`, `AdminStore`, `AccountStore`, `MapStore`, `HistoryStore`, `SecurityStore`, `RetentionStore` (together `Broker`) and their records |
| `store/engine.rs` | `AnyStore`: the store of the chosen engine; it only forwards |
| `store/backend.rs` | the replaceable store of the running broker, empty without a database |
| `store/provision.rs` | `open` (connect, create the missing database, prepare it) and `test`; TLS rule; secrets removed from errors |
| `store/postgres/` | PostgreSQL |
| `store/mysql.rs`, `store/sqlite.rs`, `store/sql_common.rs`, `store/sql_common/` | MySQL and SQLite: one body of statements included in both (`sql_common.rs` the shared helpers, `sql_common/` one file per trait and `shared.rs`); each dialect file holds its constants and connection |
| `store/kv/` | key-value engines: the traits implemented once over `KvBackend` (`memory.rs`, `redis.rs`, `dynamodb.rs`, `cassandra.rs`); `store.rs` holds the records and shared methods, `store/` one trait per file, `security.rs` and `retention.rs` the other two |
| `settings/database.rs` | `DatabaseSettings` (engine and fields), validation, the settings file form, database addresses |

Each engine is a cargo feature (`postgres`, `mysql`, `sqlite`, `cassandra`, `dynamodb`, `redis`), all in the default build; `memory` is always compiled. The module, its driver and its arms in `AnyStore`, `AnyKv` and `provision` are behind that feature (`sql` is the part the three SQL engines share, not chosen by itself). A broker built with `cargo build --release --no-default-features --features sqlite` offers only its engines on the set-up page; settings or an address that name another engine are refused with a message naming the feature (`Engine::compiled`, `Engine::not_compiled`). The tests need the default features. The CI job `engines` compiles each engine alone, and none, without warnings.

Migrations are embedded, one folder per SQL engine (`migrations/postgres`, `mysql`, `sqlite`). A released migration is never edited.

A DynamoDB endpoint in plain HTTP to another machine is refused without the opt-out, when the fields are saved and before every connection (`DatabaseSettings::check_endpoint`); an endpoint given by the AWS environment is stopped at each request (`provision::EncryptedOnly`).

## Owner check, removal and reassignment

- SQL engines: a token write is one transaction that locks the team row, then the token, then the service row (SQLite: `BEGIN IMMEDIATE`). `register` and `remove_team` also take the namespace lock after the team.
- SQL engines: `remove_team` archives the failed runs (`broken_archive`), deletes the services with their rows, then marks the team removed; `fault_events` is not touched.
- `failed_runs` merges the live runs and the archive; the run identifier is the one cursor.
- Design: [removal](architecture-removal.md); for the key-value engines the rules below are what is built.

## Definitions published again

`definitions::digest` is the SHA-256 of the document as canonical JSON (sorted keys, compact). It is kept beside the endpoint document, the client definition and each external file (`*_digests.sql`; fields of the version record on the key-value engines). The same digest writes nothing; a different one replaces the definition and records the publication and an audit entry; a row from before 1.0.1 has no digest and, when the content is equal, only gets one.

An API version label is the first path segment when it is `v` and digits (`definitions::api_version`). It is computed when read: the map lines, the clients answer and the endpoint list (`apiVersion`, with a filter `v<digits>` or `unversioned`) carry it.

## Key-value rules

- The owner of a service is kept with its name and alias (one record, one compare-and-set). Grants stored by releases before 0.4.0 become owners at start-up (first team by name); the SQL engines do it in a migration (`*_owners.sql`, lowest team id).
- Aggregates keep the rules of one record: `meta/teams` (tokens; one active token per team), `meta/accounts` (users and sessions, last administrator), `meta/names` (unique names and aliases, owner of each service).
- `services/<name>` holds versions and deployments. A document is written first under a new identifier; the write of the service record makes it visible.
- `KvBackend::transact` applies several steps (check a version, create, replace, put, delete) at once or not at all: one lock in memory, one Lua script on Redis (single server, no cluster), `TransactWriteItems` on DynamoDB, one conditional batch on Cassandra.
- Publication, deployment, verification result, alias, fault mark with its history entry, clearing, registration and reassignment are each one transaction that also requires `meta/teams` and `meta/names` to be as read (the token still active, the owner unchanged). A token revocation is a change of `meta/teams`, so no write that read the earlier state can follow it.
- Removing a team is one transaction that revokes its token, marks the team removed, hides its services and lists their names for the histories. What is stored for them is deleted afterwards, step by step; each deletion requires the service to be still marked, and an interrupted removal is finished at the next start.
- The Cassandra backend sends one lightweight transaction at a time per broker: competing Paxos rounds on the one partition time out on a loaded node.
- Cassandra transactions are atomic within one partition only, so `meta`, `services`, `faults`, `events/*` and `runs/*` share the partition `core` (collection at the start of the clustering key). Opening a database of an earlier release moves its records there (`adopt_layout`; not atomic, safe to run again; stop the older broker first).

### What is not atomic on the key-value engines

| Engines | Operation | Weaker guarantee |
|---|---|---|
| all | deletion of the data of a removed team's services | stepwise; until done, a read by service name that does not look at the names record can still return it |
| all | reads of several records (map, lists, histories) | no snapshot: a change made meanwhile may be seen in part |
| all | document chunks, run numbers, publication log | written outside the transaction: a stop can leave unused chunks, a refused result leaves a gap in the numbers, a log line can be missing |
| all | a write whose answer is lost (network, timeout) | applied wholly or not at all, but the caller does not know which |
| Redis | durability | a transaction is as durable as the server's persistence settings |
| Cassandra | brokers in different data centres | transactions use `LOCAL_SERIAL`: they are not ordered across data centres |

Limits: on Cassandra the partition `core` grows with the verification results and outage history, which are never purged. On every key-value engine each write depends on the two shared records, so many simultaneous writes retry.

- DynamoDB permissions: `DescribeTable`, `CreateTable`, `GetItem`, `PutItem`, `DeleteItem`, `ConditionCheckItem`, `Query`.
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
- `GET /api/v1/history/outages` and `/history/broken-contracts` (`api/history.rs`; `service`, `limit` up to 500, `before`), pages `/history/outages` and `/history/broken`. Broken contracts are the failed runs; those of a removed service are copied to an archive first.
- Severity: `@ContractProvider(severity = ...)` is read with the provider name by the plugin and sent as `calls[].severity`; PostgreSQL rows of older publications are rebuilt at start-up.

## Retention and the latest results

- `verification_latest` (SQL) or collection `pairs` (key-value, one record per provider) keeps the latest run of each consumer and provider; it is written with the run and read for the test badge. Migrations `*_retention.sql` and, once, the key-value start-up fill it from the stored runs.
- `RetentionStore` (`store/retention.rs`) holds the policy (off by default) and deletes: runs older than `runMonths` or beyond the newest `runLimit` of a service, and, older than `historyMonths`, audit entries, outage events and broken contracts (the failed runs of live services, with their summaries, and the archive of removed services), so no history entry outlives that setting. `retention::spawn` runs a pass at start and every hour, in batches of 1000, and records one audit entry for what it deleted (a failed run deleted for its age counts as a history entry). On the key-value engines (Cassandra included) the same deletions are made record by record.

## Imported definitions

A publication records the token that sent it or, for a browser import, the account (`publications.account_id`, migration `*_publisher.sql`). `Store::import_endpoints` creates a service that does not exist yet, without a team.

## Tests

`tests/store_conformance/` runs one body of behaviour on every engine, with writes racing removal, reassignment, revocation and clearing, and `transactions.rs` checks `transact` on each key-value engine; `store/kv/tests.rs` slips a change between the reads and the transaction of every write. It it needs Docker (PostgreSQL, MySQL, Redis, Cassandra, DynamoDB Local containers, removed at the end).
