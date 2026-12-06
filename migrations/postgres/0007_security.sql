-- SPDX-License-Identifier: GPL-3.0-only

-- Attempts counted by the limits (REQ-084, REQ-094).
CREATE TABLE limits (
    name       TEXT PRIMARY KEY,
    state      TEXT NOT NULL,
    expires_at BIGINT NOT NULL
);

-- The audit history of configuration changes (REQ-090): rows are only ever added.
CREATE TABLE audit_events (
    id         TEXT PRIMARY KEY,
    at         BIGINT NOT NULL,
    actor_type TEXT NOT NULL,
    actor      TEXT NOT NULL,
    kind       TEXT NOT NULL,
    subject    TEXT NOT NULL,
    old_value  TEXT,
    new_value  TEXT
);
