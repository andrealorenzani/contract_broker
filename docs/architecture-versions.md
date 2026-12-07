# Architecture: API versions and republication (1.0.1, planned)

Business rules: [versions, REQ-157 to REQ-160](business-versions.md); the service version and "last publish wins" are [REQ-008](business-broker.md). Decisions ADR-192 and ADR-193.

## API version from the path (REQ-157, REQ-158)

- The API version of an endpoint, of an outgoing call and of a client definition is one pure function of its path: the first path segment that is `v` followed by digits (`/v2/orders` gives `v2`, `/api/v1/orders` gives `v1`). A path without such a segment is unversioned.
- Nobody declares it by hand. It is a label inside one service version: one publication carries all its API versions, and a new publication replaces them all.
- No column is stored: the value is derived when the API page, the map or the endpoint listing reads the stored path. So no data changes with the rule.
- The API page shows the version of each endpoint and filters on it with the `apiVersion` filter (distinct from the service version filter of REQ-077). The map shows the version of each call.

## Republication (REQ-159, REQ-160)

- A publish with the same definition for a service version changes nothing: no `publications` row, no history event, and the stored definition is not rewritten.
- A publish with a changed definition replaces the stored definition (last publish wins, REQ-008), adds a `publications` row and a history event `version_changed` (the audit history of REQ-069).
- The comparison uses a SHA-256 digest of the canonical JSON (keys sorted at every level, compact form). Columns `endpoints_sha256` and `clients_sha256` on `service_versions` (SQL migrations: PostgreSQL `0008_digests.sql`, MySQL and SQLite `0005_digests.sql`); the key-value engines keep the same optional field in the version record. A missing digest (a version published before 1.0.1) is computed once from the stored document at the next publish; no backfill job.
- Deployments and verification runs are not touched by a publish (REQ-160): the deployment rows keep their version, and the next verification run compares the new definition with its counterpart.

## Tests

- `api_version`: `/v2/orders`, `/api/v1/orders`, `/orders`, `/v2`, `/v2/`, `/v2x/a` (unversioned), `/V1/a` (unversioned), `/v01/a` (`v01`), two versions in one path (the first wins).
- Endpoint listing and API filter; map call version; a publication with `/v1` and `/v2` endpoints in one service version, then a republication that drops `/v2` (replaced as a whole).
- Republication: same definition writes nothing (rows and history counted before and after); a changed one writes one `publications` row and one history event; a digest-less row is compared once.
- One shared conformance test over every engine (PostgreSQL, MySQL, SQLite, memory, Redis, DynamoDB Local, Cassandra).
- Deployment kept after a changed republication; verification after it uses the new definition.

## Limits

- The version label is a path rule: a version carried in a header or in the host is not read (as before for paths).
- Digests of definitions published before 1.0.1 are computed when first compared, so the first republication of such a version reads the stored document once.
