-- SPDX-License-Identifier: GPL-3.0-only

-- The latest run of each consumer and provider pair, for the test badge (REQ-182).
CREATE TABLE verification_latest (
    consumer   TEXT NOT NULL,
    provider   TEXT NOT NULL,
    run_id     BIGINT NOT NULL,
    failed     BOOLEAN NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (consumer, provider)
);
CREATE INDEX verification_latest_provider ON verification_latest (provider);
CREATE INDEX verification_latest_run ON verification_latest (run_id);

-- Filled from the runs stored before: names that cannot be a service name are left out.
INSERT INTO verification_latest (consumer, provider, run_id, failed, created_at)
SELECT p.consumer, p.provider, p.run_id, p.failed, r.created_at
  FROM (SELECT consumer, provider, run_id, BOOL_OR(status = 'fail') AS failed,
               ROW_NUMBER() OVER (PARTITION BY consumer, provider ORDER BY run_id DESC) AS place
          FROM verification_findings
         WHERE consumer ~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$'
           AND provider ~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$'
         GROUP BY consumer, provider, run_id) AS p
  JOIN verification_runs r ON r.id = p.run_id
 WHERE p.place = 1;

-- Retention (REQ-189, REQ-190): one row, none until it is saved.
CREATE TABLE retention (
    id             BIGINT PRIMARY KEY CHECK (id = 1),
    enabled        BOOLEAN NOT NULL,
    run_months     BIGINT NOT NULL,
    run_limit      BIGINT NOT NULL,
    history_months BIGINT NOT NULL,
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
