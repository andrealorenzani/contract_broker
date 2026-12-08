# Architecture: retention of verification runs and audit history (1.2.0)

Business rules: [verification](business-verification.md) (REQ-189), [audit history](business-history.md) (REQ-190). Decisions ADR-222, ADR-228 to ADR-231 in the private notes; Q4 answered: the latest run of a pair is deleted too (ADR-222, ADR-231). Owner's decision at the 1.2.0 build: failed runs older than `history_months` are deleted too, so no history outlives that setting (ADR-230).

## The summary of latest runs

- Table `verification_latest(consumer, provider, run_id, failed, created_at)`, one row per consumer and provider pair, written in the same transaction as the run (SQL) or in the same `transact` (key-value engines, record `pairs/<provider>`).
- It is updated only when the new run is later than the stored one, so a late write cannot move it back.
- It has no foreign key to the runs. The pass deletes a summary row together with its run (Q4 option 2: the latest run goes too, and the consumer leaves the badge until its next run).
- The migration fills it from the existing runs (one row per pair, the latest run). The conformance test compares it with a full scan of the runs.
- The summary feeds the test badge (REQ-182, [service page](architecture-service-page.md)). REQ-189 has no exception for it.

## Settings

- Table `retention` (one row) in the database, or `meta/retention` on key-value engines: `enabled` (false after the upgrade and by default), `run_months` (6), `run_limit` (200), `history_months` (6), `updated_at`.
- Area `/config/retention` on the configuration page (administrator only, REQ-040). Route `GET` and `PUT /api/v1/admin/settings/retention` (session, CSRF). The change takes effect at once for every instance that shares the database, and is audited (ADR-228).
- Validation: months from 1 to 120, limit from 1 to 10,000; out of range is refused with 422.

## The pass (REQ-189, REQ-190)

- `retention::pass(store)` runs after the migrations at start-up and then every hour from `serve`. It does nothing while `enabled` is false.
- Verification runs: delete the runs older than `run_months`, and the runs of a service that have `run_limit` newer runs of the same service (ADR-231). The latest run of a pair is deleted too when it meets a rule (ADR-222, Q4); its summary row goes with it. A failed run (a check with `fail`, REQ-070) older than `history_months` is deleted too (ADR-230); passing runs follow the run rules only.
- Audit history: when `enabled` is true, delete the outage and set/clear rows of `fault_events`, the broken-contract archive rows, the failed runs of REQ-070 (the rule above) and the audit rows (configuration changes and version changes of REQ-159) older than `history_months` (ADR-230). Entries are never deleted by hand (REQ-069).
- Batches: on SQL engines each statement deletes at most 1,000 rows, and the pass pauses between batches so a request is never blocked for longer than one batch. On key-value engines the matching runs go in one call (as built: the batch bound is not applied there; a risk, see Limits). The pass is idempotent, so several instances may run it.
- One audit entry is written for each pass that deleted something, with the counts (no silent loss of evidence). A failure is logged and does not stop the broker.

## Engines

- SQL engines: `DELETE` with bound parameters, selecting the old runs in batches by identifier; the run's findings go with it (the findings table references the run and is deleted first).
- Key-value engines: `prune_runs` reads the collections and deletes the matching runs with their summary rows in one call (as built; the atomic writes are ADR-117). The same rules apply; the cost grows with the number of runs (risk in the plan), and one call that deletes many runs is not bounded (to verify whether it is one `transact`: DynamoDB refuses more than 100 items per transaction).
- The memory engine: the pass runs, but nothing survives a restart (business rule of 0.3.0).

## Limits and NFR (1.2.0, assumptions)

- A pass over 100,000 runs completes in under 5 minutes (to measure); each SQL batch under 1 s (key-value passes: one call, not measured).
- Retention off: no delete, no pass work beyond reading the setting.
- The owner's choice deletes evidence: the audit entry of each pass is the trace. Entries are not restored (no backup in the broker).
