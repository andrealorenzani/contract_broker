# Architecture: database engines (0.3.0)

The broker keeps all its data in the database the operator chooses: MySQL, PostgreSQL, Cassandra, DynamoDB, Redis, SQLite, or the in-memory store. The choice is made on the set-up screen or on the command line. Business rules: [database engines](business-storage.md) (REQ-062 to REQ-064).

## Engines and how they store data

| Engine | Kind | Client library | Notes |
|---|---|---|---|
| PostgreSQL | SQL | `sqlx` | as in 0.2.0; database created if missing (needs the create-database right) |
| MySQL | SQL | `sqlx` | names are case sensitive, as in PostgreSQL |
| SQLite | SQL, one file | `sqlx` (bundled SQLite) | the file is the database; one writer |
| Cassandra | key-value | `scylla` | the database is a keyspace |
| DynamoDB | key-value | `aws-sdk-dynamodb` | the database is a set of tables with one prefix; on-demand billing (the owner's AWS cost) |
| Redis | key-value | `redis` | the database is a key namespace; single node or primary, no cluster |
| Memory | key-value, in process | none | nothing survives a restart; loopback listener only |

The business rules are the same for every engine: the data survives a restart on every engine except memory, and every engine gives the same answers (checked by one test suite, see the quality document).

The three SQL engines keep their constraints in the database (unique names, one active token per team, the alias index). The key-value engines keep the same rules with reservation records and one atomic step per change: `KvBackend::transact` applies several checks and writes at once or not at all (one lock in memory, one Lua script on Redis, `TransactWriteItems` on DynamoDB, one conditional batch on Cassandra). A publication is visible when its service record is written, never half-way.

Engines keep their own data layout; the broker's Rust code does not know which engine it talks to, except through the store traits.

Code layout (1.2.2, no change of behaviour): the MySQL and SQLite engines share the SQL text of `src/store/sql_common.rs`, included by both, with one file per trait in `src/store/sql_common/`; the key-value engines keep their records and shared methods in `src/store/kv/store.rs`, one trait per file in `src/store/kv/store/`. The module graph is in [code architecture](code-architecture.md).

## Set-up and creation

- Fields per engine (set-up form and settings file, [start](architecture-start.md) for the form):
  - PostgreSQL and MySQL: host, port (5432, 3306), database, user, password.
  - SQLite: file path (the parent folder must exist; the file is created if missing).
  - Cassandra: contact points (`host:port`), keyspace, replication (default one replica, for development), optional user and password.
  - DynamoDB: region, optional endpoint URL (for DynamoDB Local), table prefix (the database). No credential field: the AWS default credential chain only (decided, ADR-092).
  - Redis: host, port (6379), key namespace, optional user and password.
  - Memory: none.
- Test first: connect with a 5 s timeout, then check or create the database, then run the migrations (SQL) or write the schema marker (key-value). The settings are saved only after the test succeeds (as in 0.2.0). Takes effect at once.
- Database names: one rule for every engine, letters, digits and underscore, starting with a letter, at most 48 characters (`DatabaseName`). The name is quoted per dialect and never joined into a command without the check.
- Creation: PostgreSQL through the maintenance database `postgres`; MySQL with `CREATE DATABASE IF NOT EXISTS`; Cassandra with `CREATE KEYSPACE IF NOT EXISTS`; DynamoDB creates the tables that are missing; Redis writes its marker key only when none exists. A database that exists is used as it is.
- No right to create: the connection is refused with a message that names the missing right (for example `CREATEDB` in PostgreSQL). Nothing is saved, and the broker stays in the no-database state (REQ-049).
- Changing the engine or the database does not move data.

## Connections and secrets

- TLS by default for every host that is not on a loopback address; certificates are always verified. A plain connection to another host needs the checkbox `allowUnencrypted` on the set-up form (off by default; the choice is saved).
- The same rule holds for an address given by a flag or the environment (`CONTRACTBROKER_DATABASE_URL`), whatever its scheme says (ADR-090). The opt-out for those addresses is `--database-allow-unencrypted` or `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true` (only `true` or `false`); the address is then used as written. The form and the settings file keep their own `allowUnencrypted` / `allow_unencrypted` field.
- Address rules: `postgres://` and `mysql://` force verified TLS with name check, whatever `sslmode` or `ssl-mode` says (a private CA through `sslrootcert` or `ssl-ca`); `redis://` and `rediss://...#insecure` are refused off loopback (use `rediss://`); `sqlite:` is a local file. DynamoDB refuses plain HTTP to another machine when the AWS environment or profile names the endpoint, unless `allow_unencrypted` is set. Loopback hosts and Unix sockets need no TLS.
- Upgrading: an address of another machine whose server offers no TLS, or a certificate the system does not trust, no longer connects without the opt-out.
- Database passwords stay in the settings file, which is written with mode 0600 on Unix. They are never shown again, never logged, and removed from every error message.
- The broker stores no cloud secret. DynamoDB uses the AWS default credential chain (environment variables, an AWS profile, or the role of the machine or container), read by the AWS SDK at run time (ADR-092).
- Driver error texts are cleaned before they reach a page: the password and the connection string do not appear.
- Settings from 0.2.0 (flat PostgreSQL keys) are read as PostgreSQL and rewritten in the new form at the next save. `CONTRACTBROKER_DATABASE_URL` still accepts `postgres://`, `mysql://`, `sqlite:` and `redis://` addresses; other engines take their fields.

## Memory engine

- Data is kept in the process only. Each start begins with an empty store and the initial administrator is created again (`admin` with the password `password`, changed at the first sign-in, as in 0.1.0). A start-up warning says so.
- Decided (user answer, ADR-091): the memory engine is refused on any listener address other than loopback; from 0.4.0 also when the token listener (`--http-listen`) is not loopback (departure, ADR-119). The set-up form does not offer it then, and a settings file that selects it with a non-loopback listener stops the start with the reason in words. A shared server must use a stored engine. As built (ADR-099): the settings page lists the memory engine also off loopback; the server refuses it and the start stops with the reason.

## Key-value layout (Redis, DynamoDB, Cassandra)

- Every record is a JSON document with a version number, kept in a collection (teams, tokens, services, versions, call rows, faults, fault events, runs, users, sessions). Collections belong to one service where that is possible, so a list reads one service's records only.
- Long documents (an OpenAPI or client document close to the 10 MiB limit) are split into chunks of at most 300 KB, because a DynamoDB item is limited to 400 KB.
- Names that must be unique (team, service, alias, user name, token hash) are reserved by a record created only if absent. Owner (0.4.0, ADR-117, as built): the owner of each service, with its name and aliases, is kept in `meta/names` only; there is no copy in `services/<name>` ([removal](architecture-removal.md)).
- Publication: the new documents are written first under a new identifier; then one `transact` makes them the current version (readers follow the service record only). A crash before that leaves unreferenced documents; the start-up sweep that would remove them is not built (ADR-099).
- As built (ADR-099, ADR-117): key-value engines store aggregate records changed by `transact` (`meta/teams`, `meta/accounts`, `meta/names`, `meta/archived`, `services/<name>`), not one record per entity; the publication rule above still holds. Document chunks, run numbers and the publication log are written outside the transaction ([what is not atomic](code-storage.md)).

## Limits to know

- Each engine has its own limits and its own server: the operator runs and backs up the database server. Redis durability depends on how the Redis server saves its data.
- Cassandra and DynamoDB reads are bounded by the service scope of each collection; the business volume is assumed, not measured.
- Redis cluster is not supported in 0.3.0.
- Cassandra transactions are atomic within one partition only: the records of `meta`, `services`, `faults`, `events` and `runs` share the partition `core`, which grows with the verification results and the outage history (never purged). Transactions use `LOCAL_SERIAL`, so brokers in different data centres are not ordered against each other.
- DynamoDB needs, besides the table rights, `dynamodb:ConditionCheckItem` for the atomic writes (0.4.0).
- The SQLite file, the Redis and Cassandra servers and the DynamoDB tables are not encrypted at rest by the broker.

## Deviations as built (0.3.0, ADR-099)

The implementation departs from the plan in these points, recorded from the implementation report:

- MySQL and SQLite store times as BIGINT microseconds, not `DATETIME(6)`.
- Locks are rows of a `locks` table (the first administrator and the other exclusive steps); the advisory lock, `GET_LOCK` and `BEGIN IMMEDIATE` of the plan are not used.
- Session expiry uses the broker clock read from PostgreSQL.
- Key-value engines store aggregate records changed by `transact` (see the key-value layout above).
- No start-up sweep of orphan documents or chunks: they are left in place after a failed publication (open debt, roadmap).
- The set-up test creates the Cassandra keyspace and the DynamoDB table (the database is prepared before the settings are saved).
- The settings page lists the memory engine also off loopback; the server refuses it (see the memory engine).

## Decided questions

- DynamoDB credentials (user answer): the AWS default credential chain only; the broker stores no cloud secret; the form asks for region and optional endpoint URL (ADR-092).
- Memory engine on a shared server (user answer): refused on any address other than loopback; a stored engine is required for a shared server (ADR-091).

## Decisions

- Traits stay the contract; SQL engines have their own SQL; key-value engines share one generic store (ADR-086, ADR-087, ADR-088).
- One database name rule (ADR-089); TLS by default, also for addresses from a flag or the environment (ADR-090); settings per engine (ADR-093); visibility by one pointer write (ADR-094).
- 0.4.0 (ADR-119, ADR-113 to ADR-117): owner migrations `0005_owners` (PostgreSQL) and `0002_owners` (MySQL, SQLite); the atomic step `KvBackend::transact` on the key-value engines (replaces the no-multi-item rule of ADR-094 for dependent writes); owner kept in `meta/names` only; team removal and reassignment per engine in [removal](architecture-removal.md).
- Decision numbers ADR-086 to ADR-099 are listed in the architecture decision log.

## Fault details and engine features (1.1.0)

- Fault details (REQ-169, ADR-208, ADR-209): the current fault row gains `description` (default empty) and `severity` (default `HIGH`, values `WARNING`, `HIGH`, `CRITICAL`) through one migration per SQL engine, with defaults so that existing rows stay valid. Key-value engines add the same two fields to the fault record with defaults. The history of fault changes (`fault_events`) does not change.
- Engine features (REQ-178, ADR-212): Cargo features `postgres`, `mysql`, `sqlite`, `cassandra`, `dynamodb`, `redis`, all in the default set; the memory store is always compiled. A build with one engine compiles; the release executables keep every engine.
- DynamoDB endpoints (REQ-174): see [hardening](architecture-hardening.md).

## Verification summary, retention and paging (1.2.0)

- Migrations (next free number per engine: PostgreSQL `0010`, MySQL and SQLite `0007`): table `verification_latest` (the latest run per consumer and provider, backfilled from the runs) and table `retention` (one row, off by default). Key-value engines: records `pairs/<provider>` and `meta/retention`, written in the same `transact` as the run or the setting (ADR-222, ADR-228). The browser import (batch 7) adds the publisher account next to the token: `account_id`, nullable, with `token_id` nullable and one of the two set (PostgreSQL `0011`, MySQL and SQLite `0008`; ADR-235).
- Retention deletes in batches of at most 1,000 rows on SQL engines (key-value engines: one call per pass, as built), from the runs and the history tables; the rules are in [retention](architecture-retention.md). Paging of the lists and the total header: [paging](architecture-paging.md).
