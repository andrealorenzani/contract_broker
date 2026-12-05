-- SPDX-License-Identifier: GPL-3.0-only

-- Severity and endpoints of the recorded calls; NULL details are rebuilt by the broker.
ALTER TABLE service_calls ADD COLUMN severity TEXT NOT NULL DEFAULT 'HIGH'
    CHECK (severity IN ('WARNING', 'HIGH', 'CRITICAL'));
ALTER TABLE service_calls ADD COLUMN details JSONB;

-- The history of faults and outages: rows are only ever added.
CREATE TABLE fault_events (
    id         TEXT PRIMARY KEY,
    service    TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('set', 'clear', 'outage')),
    actor_type TEXT NOT NULL CHECK (actor_type IN ('team', 'account', 'operator')),
    actor      TEXT NOT NULL,
    at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    severity   TEXT,
    affected   JSONB
);
CREATE INDEX fault_events_service ON fault_events (service, id);
CREATE INDEX verification_runs_failed ON verification_runs (id DESC) WHERE outcome = 'fail';
