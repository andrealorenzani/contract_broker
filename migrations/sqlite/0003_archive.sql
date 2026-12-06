-- SPDX-License-Identifier: GPL-3.0-only

-- The failed verification runs of removed services (REQ-070): rows are only ever added.
CREATE TABLE broken_archive (
    run_id      INTEGER PRIMARY KEY,
    service     TEXT NOT NULL,
    team        TEXT NOT NULL,
    version     TEXT NOT NULL,
    environment TEXT NOT NULL,
    findings    TEXT NOT NULL,
    created_at  INTEGER NOT NULL
);
CREATE INDEX broken_archive_service ON broken_archive (service, run_id);
