-- SPDX-License-Identifier: GPL-3.0-only

-- Attempts counted by the limits (REQ-084, REQ-094).
CREATE TABLE limits (
    name       VARCHAR(200) PRIMARY KEY,
    state      TEXT NOT NULL,
    expires_at BIGINT NOT NULL
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

-- The audit history of configuration changes (REQ-090): rows are only ever added.
CREATE TABLE audit_events (
    id         VARCHAR(36) PRIMARY KEY,
    at         BIGINT NOT NULL,
    actor_type VARCHAR(20) NOT NULL,
    actor      VARCHAR(100) NOT NULL,
    kind       VARCHAR(30) NOT NULL,
    subject    VARCHAR(300) NOT NULL,
    old_value  LONGTEXT,
    new_value  LONGTEXT
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;
