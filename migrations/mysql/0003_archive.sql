-- SPDX-License-Identifier: GPL-3.0-only

-- The failed verification runs of removed services (REQ-070): rows are only ever added.
CREATE TABLE broken_archive (
    run_id      BIGINT PRIMARY KEY,
    service     VARCHAR(100) NOT NULL,
    team        VARCHAR(100) NOT NULL,
    version     VARCHAR(128) NOT NULL,
    environment VARCHAR(100) NOT NULL,
    findings    LONGTEXT NOT NULL,
    created_at  BIGINT NOT NULL
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE INDEX broken_archive_service ON broken_archive (service, run_id);
