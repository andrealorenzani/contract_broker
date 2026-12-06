# Architecture: audit history (0.3.0)

The broker keeps two histories so that a team can see later what was declared and which contracts were found broken. Business rules: [audit history](business-history.md) (REQ-069, REQ-070).

## Outage history (REQ-069)

- Table `fault_events`: one row per declaration: `kind` is `outage` (a declaration through `POST .../outage`, with its answer), `set` (a faulty mark set by the page, MCP, the team's `PUT` route or the command line) or `clear`.
- Each row records the service, the actor (`actor_type` `team`, `account` or `operator`, and the name of the team or account; empty for the operator), the time, and for an outage the severity and the affected components returned.
- Rows are only added. The code has no update or delete for them, and no route changes or removes an entry.
- Identifiers are time-ordered (UUIDv7), so the newest entry is the one with the largest identifier.
- Reading: `GET /api/v1/history/outages?service=<name>` (open read, REQ-006). The page `/history` shows the same list to signed-in readers (REQ-069).

## Broken contracts (REQ-070)

- Every verification run that failed is already stored (ADR-024 keeps every run and its findings). The history reads those rows: runs with outcome `fail`, with the findings that failed, the service, the version, the environment, the consumer and the provider, and the time.
- Nothing is copied, so the two records cannot drift apart.
- Reading: `GET /api/v1/history/broken-contracts?service=<name>` (open read) and the page `/history` (signed-in readers).

## Paging

- Newest first. `limit` defaults to 100 and is at most 500. `before` is an opaque cursor taken from the last entry of the previous page.
- A request beyond the limit is cut to the maximum, not refused.

## Limits

- The history shows the declarations as they were made. A wrong declaration stays in the history; no entry can be corrected or removed in 0.3.0. From 0.4.0 a team's removal copies the failed runs of its services to an archive before they are deleted, and the read merges the archive with the live runs (ADR-116, [removal](architecture-removal.md)).
- No time limit: histories are kept as long as the database is (assumption, business).
- Memory engine: the histories are lost at a restart, like all data (business).

## Decisions

- Append-only events for declarations; no copy of verification data (ADR-097).
- Open reads like the other reads (REQ-006); the page for signed-in readers.
