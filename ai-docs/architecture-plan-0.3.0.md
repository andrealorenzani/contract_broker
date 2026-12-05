# PLAN 0.3.0 (architect, for the Principal Engineer)

Business: REQ-062 to REQ-064 (docs/business-storage.md), REQ-065 to REQ-067 (docs/business-map.md, "Outages and severity"), REQ-068 (docs/business-plugin.md), REQ-069, REQ-070 (docs/business-history.md). Business decisions: ai-docs/business.md § Decisions (0.3.0). Human docs written at PLAN: docs/architecture-storage.md, docs/architecture-outage.md, docs/architecture-history.md (all "planned"). Decisions: ADR-086 to ADR-098 in ai-docs/architecture.md.

## Open items

- [SEVERE, Q1, closed] DynamoDB credentials: the user chose the default AWS chain only; the broker stores no cloud secret (ADR-092).
- [SEVERE, Q2, closed] Memory store on a non-loopback listener of `serve`: the user chose refused on any non-loopback address (ADR-091).
- [TECHNICAL] Start-up warning for the memory store on loopback (data lost, initial administrator recreated at each start); refusal on any other listener address (Q2, ADR-091).
- [TECHNICAL] Cassandra replication: set-up field, default SimpleStrategy with replication factor 1 (development); NetworkTopologyStrategy with the data-centre name when the operator sets one.

## Components (new or changed)

- `model` (changed): `DatabaseName` (regex `^[A-Za-z][A-Za-z0-9_]{0,47}$`, valid for every engine; quoted in SQL DDL; never interpolated unchecked), `Engine` (`postgres`, `mysql`, `sqlite`, `cassandra`, `dynamodb`, `redis`, `memory`), `Severity` (ordered `Warning < High < Critical`, serde as `WARNING`, `HIGH`, `CRITICAL`; default `High`).
- `settings` (changed): `[database]` with `engine` and one table per engine (fields below); a 0.2.0 file (flat `[database]` keys) is read as `engine = "postgres"` (ADR-093).
- `store` (changed): traits `Store`, `AdminStore`, `AccountStore` unchanged in shape (business contract). `store::backend` holds `Option<Arc<dyn Broker>>`-like state (the same lock pattern as 0.2.0) and gets the engine from settings.
  - `store::postgres` (exists; moved to be one of the SQL engines; SQL files in `migrations/postgres/`).
  - `store::mysql`, `store::sqlite` (new SQL engines, own SQL text and own `migrations/mysql/`, `migrations/sqlite/`).
  - `store::kv` (new): `KvStore<B: KvBackend>` implements the three traits once, for every key-value engine. `KvBackend` has only: `get(collection, key)`, `put(collection, key, value)`, `create(collection, key, value) -> bool` (only if absent), `replace_if(collection, key, expected_version, value) -> bool` (compare and set), `list(collection) -> Vec<(key, value)>` (paged inside the adapter).
  - `store::kv::memory` (new, `MemoryBackend`: `RwLock<HashMap>`), `store::kv::redis`, `store::kv::dynamodb`, `store::kv::cassandra` (new adapters, each implements `KvBackend` and `ensure`).
  - `store::provision` (new): per engine `ensure_database(settings) -> Result<(), ProvisionError>`: exists or create, with the rights check (REQ-063).
- `definitions` (changed): a call may carry `severity` (`WARNING`, `HIGH`, `CRITICAL`; absent means `HIGH`); any other value gives 422.
- `map` (changed, pure): `affected(down, edges, faults?) -> Vec<AffectedComponent>` next to `build`; the rules of REQ-066 and REQ-067 are pure functions with unit tests.
- `api` (changed): `POST /api/v1/services/{service}/outage` (team token covering the service, body empty or `{}`, read with the 4 KiB limit of ADR-056), `GET /api/v1/history/outages`, `GET /api/v1/history/broken-contracts` (open reads, REQ-006), set-up route `PUT /api/v1/setup/database` accepts the engine fields.
- `web`, `ui`: set-up page (engine choice, the fields of the chosen engine, labels; "memory (no database server)"), page `/history` (signed-in readers, REQ-069 and REQ-070), the outage answer is not on a page.
- `admin` and CLI: `config database set --engine <name> ...` with the same validation; `admin fault set|clear` record history with actor `operator`.
- Java: `contract-annotations` `ContractProvider.severity()` (enum `Severity`, default `HIGH`); `contract-analysis` reads the nearest `@ContractProvider` severity per call (the same nearest-wins rule as the name, REQ-014); `contract-core` client model call field `severity`; `contract-maven-plugin` sends it in the client definition (REQ-068); a call without an annotation is `HIGH`.

## Settings fields per engine (set-up form and `settings.toml`)

| Engine | Fields | Notes |
|---|---|---|
| postgres | host, port (5432), database, user, password | maintenance database `postgres` for creation |
| mysql | host, port (3306), database, user, password | `CREATE DATABASE IF NOT EXISTS` |
| sqlite | file path | parent folder must exist; file created if missing |
| cassandra | contact points `host:port` list, keyspace, replication (default SimpleStrategy 1), optional user and password | keyspace = database |
| dynamodb | region, optional endpoint URL (DynamoDB Local), table prefix (= database) | no credential field (AWS default credential chain only, ADR-092); on-demand billing |
| redis | host, port (6379), key namespace (= database), optional user and password | single node or primary; no cluster in 0.3.0 |
| memory | none | not persisted; loopback listener only (Q2, ADR-091) |

Common: `allowUnencrypted` (default off, ADR-090), TLS options per engine (on by default for non-loopback hosts).

## Data flows

- Set-up: fields -> validate (`DatabaseName`, ports, TLS rule) -> connect with a 5 s timeout -> `ensure_database` -> migrations (SQL) or `ensure` (KV: marker item `meta/schema`) -> first administrator (ADR-048 rule) -> settings file written (atomic, 0600) -> store swapped. Save happens only after the test (0.2.0 rule kept). Failure: nothing saved, reason in words, secret never in the message.
- Client publication: `definitions` checks severity -> one unit writes `service_versions.clients` and the rows of `service_calls` for that version (severity = highest call severity per pair; `details` = list of `{endpoint: "METHOD /path", severity}`); the publications row is written after the commit (ADR-094).
- Outage: `auth` (team token, grant) -> `map::affected` over the latest version with clients of each service (ADR-075 order) -> set fault (`set_by` team) -> `fault_events` row kind `outage` with the answer -> 200 JSON. Order: the answer is computed before the fault is written, then both are written.
- Verification with status fail: existing `verification_runs` and `verification_findings` rows; the history page and the REST read filter them (no copy, ADR-097).
- Start-up re-derivation: service_calls rows with `details` NULL (published before 0.3.0) are rebuilt from `service_versions.clients` once, idempotent (ADR-095); such pairs count `HIGH`.

## Data model (SQL engines, migration 0004 per dialect)

- `service_calls`: add `severity` (text, `WARNING|HIGH|CRITICAL`, default `HIGH`) and `details` (jsonb in PostgreSQL, JSON in MySQL, text in SQLite; nullable until re-derived).
- `fault_events(id, service, kind, actor_type, actor, at, severity null, affected null)`: `kind` `set|clear|outage`; `actor_type` `team|account|operator`; `actor` the team or username, empty for operator; `affected` the answer JSON of an outage. `id` UUIDv7 (uuid in PostgreSQL, BINARY(16) in MySQL, BLOB in SQLite), sorted by id = time order; index `(service, id)`. Append only: no update or delete statement exists in the code.
- MySQL: `teams.name` and `services.name`, `services.alias` with `utf8mb4_bin` collation (names are case sensitive as in PostgreSQL); `api_tokens_active` via a generated column `active_team_id` (`CASE WHEN revoked_at IS NULL THEN team_id END`) with a unique index (no partial index in MySQL); timestamps `DATETIME(6)` in UTC.
- SQLite: WAL mode, `busy_timeout` set, foreign keys on; partial unique index as in PostgreSQL; a single writer pool.
- Migration numbering per dialect starts at `0001`. The existing `migrations/*.sql` move to `migrations/postgres/` unchanged (sqlx checksums the content, not the path). Never edit 0001 to 0003 content.

## KV layout (Redis, DynamoDB, Cassandra, memory)

- Collections (names are the principle, exact key bytes are the Principal Engineer's): `meta` (schema), `teams`, `tokens` (by id), `token_hash` (reservation by SHA-256), `services`, `alias` (reservation), `versions/<service>` (endpoints and clients per version), `head/<service>` (commit pointer per kind and version), `calls/<service>` (service_calls rows), `faults`, `publications/<service>`, `deployments/<service>`, `runs/<service>` (runs and findings), `users`, `user_name` (reservation), `sessions`, `fault_events/<service>`.
- Collections are scoped by parent service so every scan is bounded (Cassandra partition, DynamoDB key prefix, Redis set).
- Values are JSON documents with a `version` number for compare and set. Values over 300 KB are split into chunks `<key>#<n>` (DynamoDB item limit 400 KB); the parent record holds the chunk count; a read reassembles.
- Engine mapping:
  - Redis (`redis` crate): string keys with the namespace prefix; `create` is `SET NX`; `replace_if` is a Lua compare-and-set script (EVAL); `list` by a set per collection (`SSCAN`, never `KEYS`); no MULTI needed.
  - DynamoDB (`aws-sdk-dynamodb`): one table `<prefix>_kv` with partition key `coll` and sort key `key`; `create` is `attribute_not_exists`; `replace_if` a conditional update on `version`; `list` a paged Query (1 MB pages followed to the end); tables created with PAY_PER_REQUEST; the marker item in `meta` is the "database exists" test.
  - Cassandra (`scylla`): one table `kv (coll text, key text, value blob, version bigint, PRIMARY KEY ((coll), key))`; `create` is `INSERT ... IF NOT EXISTS`; `replace_if` is `UPDATE ... IF version = ?`; `list` by partition; keyspace created with `CREATE KEYSPACE IF NOT EXISTS` (replication per settings); prepared statements only.
  - Memory: `HashMap` in a `RwLock`; no persistence.
- Visibility rule (ADR-094): a publication writes its documents under a new id first, then one conditional `replace_if` on `head/<service>` makes them visible; readers follow `head` only. Orphan documents of a failed publication are ignored and removed by a start-up sweep (TECHNICAL).
- Uniqueness (names, aliases, one active token per team, bootstrap of the first administrator) = `create` on a reservation key. No engine-specific lock is used by shared code.

## Atomicity per operation (all engines)

- Token replacement (revoke old, issue new): SQL one transaction; KV: one `replace_if` on the team's token head, then `create` of the new token record and reservation (the `token_hash` reservation is new, so no clash).
- Alias set: SQL unique index plus the check in one transaction; KV: `create` on the `alias` reservation, then `replace_if` on the service record; a failed second step removes the reservation (compensation, tested).
- First administrator: PostgreSQL advisory lock (0.2.0 kept); MySQL `GET_LOCK`; SQLite `BEGIN IMMEDIATE`; KV `create` on `meta/bootstrap`. Exactly one administrator under concurrent start-ups (tested).

## Outage and severity rules (for the code)

- `affected(down)`: for each caller C of the down service D (latest version with clients of C, provider matched by name or alias, self-calls dropped): severity = max over its calls (`CRITICAL` if any, `WARNING` only if all, else `HIGH`); functionality entries `{type: "consumer", endpoint: "METHOD /path"}` for each call's endpoint.
- For each provider P that D calls: severity `WARNING` (always); entries `{type: "producer", endpoint: "METHOD /path"}` for each call of D to P.
- A service in both sets: one entry, severity = max of the two, both kinds of entries.
- Output sorted by `name` (canonical service name, not alias), entries sorted by type then endpoint, no duplicates.
- Answer JSON: `{"affectedComponents": [{"name": "...", "severity": "...", "affectedFunctionality": [{"type": "consumer|producer", "endpoint": "..."}]}]}`. Empty list when nothing calls or is called.
- The down service is marked faulty with `set_by` team (REQ-058 scope). A component can only declare its own outage: the token must cover the down service (business rule), so a consumer that sees a provider down cannot declare it with its own token (consequence to tell users).
- MCP is not extended in 0.3.0 (business decision).

## Test plan (Principal Engineer, one run at the end; Docker needed)

- Conformance suite (one body of behavioural tests, `tests/store_conformance/`), run against: memory, SQLite (tempdir file), PostgreSQL, MySQL, Redis, Cassandra, DynamoDB Local (containers via `testcontainers-modules` where a module exists, else `GenericImage`). Cases: name uniqueness (case-sensitive), alias uniqueness and rename, one active token per team under 16 concurrent issues, token replacement with no gap, publication visibility (no partial read during publish), first administrator exactly once under 8 concurrent starts, history append order and no update path, outage answer, database create-if-missing and reuse, missing creation right gives a refusal (PostgreSQL role without CREATEDB, MySQL without CREATE).
- Unit: `map::affected` rules (REQ-066, REQ-067: all WARNING, mixed, missing severity, both directions, both ways once, aliases, self-call), `DatabaseName`, `Severity` ordering, settings compatibility (0.2.0 file read as PostgreSQL, env URL schemes), chunking and reassembly at 300 KB boundaries, KV `replace_if` on stale version.
- API: outage 200 and 403 out of scope and 404 unknown and 503 without database; history 100 default, 500 max, cursor; no PUT, PATCH or DELETE under `/api/v1/history`; set-up with each engine (validation errors only; a real connection test per container); memory refused on a non-loopback listener (Q2); DynamoDB settings have no credential field (Q1).
- Java: annotation default, analysis of severity from nearest annotation (fixture), client definition with and without `severity`, plugin publication sends severity.
- Feature coverage: each REQ-062 to REQ-070 test annotated `// covers: REQ-NNN`; Java tests `// covers: REQ-068`.
- Rust line coverage stays at 85% or more: the SQL engines and the adapters are covered by the containers; the memory backend and the KV logic by unit tests (no coverage through containers only).

## Ordered steps for the Principal Engineer (each with its tests, the suite once at the end)

1. `model`: `DatabaseName`, `Engine`, `Severity`; unit tests (REQ-062, REQ-063, REQ-067).
2. `settings`: `[database]` by engine, 0.2.0 compatibility, env URL schemes; `save_atomic` unchanged; tests (REQ-062, REQ-047, REQ-051).
3. `store::kv` core with `MemoryBackend`: `KvStore` implements the traits; chunking; `replace_if`; conformance suite created with the memory run (REQ-064, REQ-069, REQ-070 cases).
4. `store::backend`: engine switch and `ensure` flow; memory engine selectable on a loopback listener only (ADR-091); no-database state kept (REQ-049, REQ-064); start-up warning for memory.
5. `store::provision` and SQLite engine: file creation, `migrations/sqlite/0001..0004`; conformance on SQLite (REQ-062, REQ-063).
6. PostgreSQL: move to `migrations/postgres/`, `CREATE DATABASE` through the maintenance database with the rights refusal, migration 0004; conformance (REQ-062, REQ-063, REQ-069).
7. MySQL: `store::mysql`, `migrations/mysql/`, collation and generated column; conformance with a container (REQ-062, REQ-063).
8. Redis adapter, then DynamoDB adapter, then Cassandra adapter (each: `KvBackend`, `ensure`, conformance with a container) (REQ-062, REQ-063).
9. Set-up: API and page with the engine fields, TLS rule, error texts (no secret), CLI `config database set --engine` (REQ-047, REQ-050, REQ-062, REQ-064).
10. Client definitions: `severity` in `definitions`, `service_calls.details` and `severity`, re-derivation at start-up (REQ-068 on the broker side, REQ-066, REQ-067).
11. `map::affected` and `POST /api/v1/services/{service}/outage` (REQ-065, REQ-066, REQ-067); MCP untouched.
12. `fault_events` written by every set or clear path (REST, admin page, MCP, CLI); history reads and page `/history` (REQ-069, REQ-070).
13. Java: annotation, analysis, `contract-core` model, plugin publication with fixtures (REQ-067, REQ-068).
14. Quality suite once: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `scripts/coverage.sh --fail-under 85`, `scripts/java-coverage.sh --fail-under 85`, `scripts/feature-coverage.sh`; report line coverage (one decimal) and feature coverage.

## NFR targets 0.3.0 (assumptions, not measured)

- Outage answer p95 under 300 ms on PostgreSQL for 500 services and 5,000 calls (same as the map, ADR-075); other engines: under 1 s (assumption).
- Set-up test (connect, create or check, migrate) within 10 s; connect timeout 5 s.
- History: at most 500 entries per request, default 100; newest first.
- Start-up re-derivation under 5 s for 500 services (assumption).
- Container image: 60 MB compressed target (0.1.0) is at risk with the AWS SDK; measure at release and record the new target by ADR if exceeded.
- Release binary size and build time: measured at release, no target set.
- Concurrency: one active token per team and one administrator under concurrency in every engine (tests above).

## Security points (0.3.0)

- Identifiers: `DatabaseName` before any DDL; quoted per dialect; prepared or bound values only; no `KEYS` or user glob in Redis; CQL prepared statements; DynamoDB expression attribute names and values.
- Secrets: passwords in the settings file, mode 0600 on Unix (ADR-069); no AWS secret is stored (Q1, ADR-092); types holding them have no `Debug`; logs name the database and engine, never the secret; driver error text is passed through a filter that removes the password and the connection string.
- Connections: TLS by default for non-loopback hosts (ADR-090); plain connections to non-loopback hosts need `allowUnencrypted`; certificate verification on (no "accept invalid certificates" option).
- Creation rights: the broker creates a database only with the right the account has; a refusal names the missing right.
- Outage: team token and grant (REQ-058 scope); body read with the 4 KiB limit; no body fields are used.
- History: read-only routes; cursors are opaque and bounded; no route writes or deletes history.
- Memory engine: data in process memory only; the initial administrator is recreated at each start (ADR-048 rule with the memory store); the engine is refused on any non-loopback listener (Q2, ADR-091).

## Risks (for the roadmap or the release)

- Scope is large: six engines, three new client libraries, outage and history. Batches are suggested at release (business). Risk of a late or partial 0.3.0; the conformance suite is the gate.
- Docker is needed for the Rust coverage run (containers for PostgreSQL, MySQL, Redis, Cassandra, DynamoDB Local). Without Docker the run cannot reach the coverage gate.
- Cassandra and DynamoDB limits: partition size per collection (bounded by service scope), item size (chunks), throughput cost on DynamoDB (on-demand billing is the owner's AWS cost).
- Redis durability depends on the server configuration (AOF or RDB), the operator's responsibility; Redis cluster is not supported.
- Cassandra LWT costs latency (about four round trips per conditional write); acceptable at the business volume (assumption).
- `scylla` and `aws-sdk-dynamodb` add a large dependency tree: licence check of the transitive tree at coding time (`cargo tree`, `cargo info`); MSRV 1.94 and 1.94.1, below the project's 1.100.
- SQLite bundles the C library (`libsqlite3-sys`); a C compiler is needed on every build platform (already present on the CI runners and in the container build stage).
- Changing engine does not move data (business); a 0.2.0 PostgreSQL database keeps working unchanged after upgrade (migration 0004 only adds columns and a table).
- Existing faults table: `set_by` text stays for compatibility; `fault_events` is the history.
- The page and REST history for broken contracts expose verification findings to every reader (open reads, REQ-006): same as the existing verification reads; no new data is exposed.
