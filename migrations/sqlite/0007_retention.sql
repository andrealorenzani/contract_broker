-- SPDX-License-Identifier: GPL-3.0-only

-- The latest run of each consumer and provider pair, for the test badge (REQ-182).
CREATE TABLE verification_latest (
    consumer   TEXT NOT NULL,
    provider   TEXT NOT NULL,
    run_id     INTEGER NOT NULL,
    failed     BOOLEAN NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (consumer, provider)
);
CREATE INDEX verification_latest_provider ON verification_latest (provider);
CREATE INDEX verification_latest_run ON verification_latest (run_id);

-- Filled from the runs stored before: names that cannot be a service name are left out.
INSERT INTO verification_latest (consumer, provider, run_id, failed, created_at)
SELECT p.consumer, p.provider, p.run_id, p.failed, r.created_at
  FROM (SELECT consumer, provider, run_id, MAX(status = 'fail') AS failed,
               ROW_NUMBER() OVER (PARTITION BY consumer, provider ORDER BY run_id DESC) AS place
          FROM verification_findings
         WHERE length(consumer) <= 100 AND consumer GLOB '[A-Za-z0-9]*'
           AND consumer NOT GLOB '*[^A-Za-z0-9._-]*'
           AND length(provider) <= 100 AND provider GLOB '[A-Za-z0-9]*'
           AND provider NOT GLOB '*[^A-Za-z0-9._-]*'
         GROUP BY consumer, provider, run_id) AS p
  JOIN verification_runs r ON r.id = p.run_id
 WHERE p.place = 1;

-- Retention (REQ-189, REQ-190): one row, none until it is saved.
CREATE TABLE retention (
    id             INTEGER PRIMARY KEY CHECK (id = 1),
    enabled        BOOLEAN NOT NULL,
    run_months     INTEGER NOT NULL,
    run_limit      INTEGER NOT NULL,
    history_months INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);
