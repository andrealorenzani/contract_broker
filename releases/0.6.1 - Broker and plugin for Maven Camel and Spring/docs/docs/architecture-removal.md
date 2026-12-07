# Architecture: team removal, reassignment and owner checks (0.4.0)

Business rules: [teams and services](business-broker.md) (REQ-031, REQ-072, REQ-081, REQ-082), [roles](business-access.md) (REQ-036), [history](business-history.md) (REQ-069, REQ-070). Status: built in 0.4.0. The points where the build differs from the first design are listed at the end.

## Removing a team (REQ-081)

- Who: a writer or an administrator. Routes: `DELETE /api/v1/admin/teams/{team}` (session, CSRF) and `contract_broker admin team remove <team>`. The page asks for the team name typed again before the removal (ADR-120).
- Effects, in one atomic step on the SQL engines and on the first step of the key-value engines (table below):
  1. the team is marked removed and its active token is revoked at once: the next request with it gets 401;
  2. each service the team owns is deleted with everything stored for it: versions, definitions, deployments, verification results, service calls, faulty state and notifications; its name and its aliases are released;
  3. before the deletion, the failed verification runs of those services are copied to the broken-contract archive (ADR-116);
  4. the outage history (`fault_events`) is not touched: it has no foreign key to services and stays;
  5. the team's name stays reserved: the team is no longer listed and `GET /api/v1/teams/{team}` answers 404 (ADR-106, ADR-113).
- Afterwards a verify or publish with another team's token registers a service of the same name anew (REQ-072). The new service starts with no definitions or verification results of its own. Its outage history under that name is still shown: the history is kept by name, so a new owner sees the earlier declarations of that name (owner's decision, option A: the history stays under the service name and is shown to everyone as recorded).

## Reassigning a service (REQ-082)

- Who: an administrator only (REQ-036). Route: `PUT /api/v1/admin/services/{service}/team` with body `{"team": "<name>"}` (session, admin, CSRF), 204. Command: `contract_broker admin service assign <service> <team>` (REQ-050). The page offers it as one "assign a service" form on the team page, shown to administrators only.
- The target team must exist and must not be removed (404 otherwise). An unknown service answers 404.
- Effects, atomic: the owner changes; from that moment the former team's token is refused for the service (403); the service keeps its definitions, deployments, verification results, faulty state and history. The change is not written to the outage or broken-contract history (REQ-082, assumption).
- Works also for an unowned service left by the migration of grants (ADR-104).

## Owner check and atomic writes (ADR-115)

- `auth` turns a bearer token into a team (401 for an unknown or revoked token) and refuses early a write to a service owned by another team (fast refusal, kept as built). The store does not rely on it: it checks again inside the write.
- Every write on a service (publish, deployment, Swagger file, verification result, alias, fault, outage, registration) is one store operation that receives the team and the token. In the same atomic step the store checks: the team is not removed; the token is the team's active token; the service's owner is the team. Then it writes. Refusals: 403 when the owner is another team or none, 404 when the service does not exist, 401 when the token fails.
- Removal and reassignment take the same locks or conditions, so no write can land after the owner has changed, and a write that lands before the change is removed with the service.
- Lock order on the SQL engines: team row (`FOR UPDATE`), then the token row, then the service row. Registration and removal also take the namespace lock after the team. Every operation follows this order, so there is no deadlock between a write and a removal.

## Key-value realisation (ADR-117, as built)

- One primitive, `KvBackend::transact`, applies several steps (check a version, create, replace, put, delete) all or nothing. Every dependent write is one `transact` guarded by the versions of `meta/teams` and `meta/names`: the token is still active and the owner is unchanged.
- The owner of a service lives in `meta/names` only (with its name and its aliases). There is no copy in `services/<name>`; the copy design of the first plan is dropped (ADR-119 item 4).
- Removal is one `transact`: the team in `meta/teams` (removed, token revoked), the services of the team in `meta/names` (marked `removing`, hidden from reads), their names in `meta/archived` (for the histories).
- Then the sweep, per service: copy its failed runs to `archive/<service>` (items keyed by run id), delete its collections in batches of at most 100 items per step, each delete guarded by the `removing` mark, then release the name and the aliases. The sweep runs again at each start until nothing is left; each step is idempotent, so an interrupted removal is finished at the next start.
- Former grants are read once at start-up; the backfill gives the owner by first team name (byte order, ADR-119 item 4).

## How each engine does it

| Engine | Owner check and write | Removal | Reassignment |
|---|---|---|---|
| PostgreSQL, MySQL | one transaction: lock the team row, the token row and the service row (`FOR UPDATE`), check, write | one transaction: lock the team and its services, copy failed runs to `broken_archive`, delete the children and the service rows, set `teams.removed_at`, revoke the token | one transaction: lock the target team and the service row, update `services.team_id` |
| SQLite | `BEGIN IMMEDIATE` (one writer) with the same checks | same transaction as PostgreSQL | same transaction |
| Redis | one Lua script (single server, no cluster) reads the team state, the token hash, the owner and the versions, then writes or refuses | `transact` (teams, names, archived set), then the sweep | `transact` with the version guards |
| DynamoDB | `TransactWriteItems` with `ConditionCheckItem` on the team and name items plus the writes (the database role needs `dynamodb:ConditionCheckItem`) | `transact`, then the sweep | `transact` with condition checks |
| Cassandra | one conditional batch in partition `core` (the records of `meta`, `services`, `faults`, `events` and `runs` share it; `LOCAL_SERIAL`, no batch across partitions) | `transact`, then the sweep | `transact` in `core` |
| Memory | one lock around the check and the write | one lock for the first step, then the same sweep | one lock |

## Histories across removal (ADR-116)

- Outage history: `fault_events` is append-only and has no foreign key to services. Its rows stay, with the service name, the team name and the time as recorded (REQ-069).
- Broken contracts: the failed runs of a removed service are copied to an archive before the service is deleted: SQL table `broken_archive` (run id, service, team name as recorded, version, environment, consumer, provider, findings, time); key-value items `archive/<service>` keyed by run id. The read `GET /api/v1/history/broken-contracts?service=` merges the live failed runs and the archive, newest first, with the run id as its cursor (REQ-070; ADR-119 item 12).
- The archived team name is stored but no read exposes it (ADR-119 item 13).
- Migration numbers (ADR-119 item 5): the archive table is a new migration: PostgreSQL `0006_archive.sql`, MySQL and SQLite `0003_archive.sql`. The owner migrations are `0005_owners` (PostgreSQL) and `0002_owners` (MySQL, SQLite).
- Alternatives refused: keep the verification runs with the service deleted (needs relaxed foreign keys and orphan rows on every read path); keep the verification results (contradicts REQ-081 as written).

## Limits, risks and NFR targets

- A writer can remove any team (REQ-036 as written): one action deletes another team's definitions. Control: the page asks for the team name typed again (ADR-120); there is no undo for definitions (the history is kept).
- The archive and the history are not deleted by anyone in the interface (no route, as in 0.3.0).
- Reassignment and removal are not written to a history: who removed or moved a team is known only from the logs (risk; a team event log is future work).
- Key-value engines: every dependent write depends on the two shared records (`meta/teams`, `meta/names`), so simultaneous writes retry. `meta/names` holds all names in one item: DynamoDB limits an item to 400 KB (about 3 000 names with long names; risk). Cassandra partition `core` grows with the verification results and the outage history, which are never purged.
- Not atomic on key-value engines: the deletion of a removed team's data (stepwise; until the sweep is done, a read by service name that does not look at the names record can still return it). Details in [storage](architecture-storage.md).
- NFR targets (assumptions, not measured): removal of a team with 100 services under 5 s on a SQL engine; reassignment under 50 ms; the key-value sweep runs in batches of at most 100 items per step.

## Departures from the first design (ADR-119, as built)

- Early owner check kept in `auth` as a fast refusal; the store re-checks inside the write (ADR-115 said `auth` only resolves the token).
- Key-value owner kept only in `meta/names`; the copy in `services/<name>` and its start-up repair were not built (ADR-117).
- Broken-contract cursor is the run id, not (time, run id) (ADR-116).
- The archived team name is not exposed by any read.
- One "assign a service" form on the team page, shown to administrators only (ADR-120).
