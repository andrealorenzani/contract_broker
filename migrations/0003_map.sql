-- SPDX-License-Identifier: GPL-3.0-only

-- Aliases share one namespace with the service names (checked by the broker under a lock).
ALTER TABLE services ADD COLUMN alias TEXT
    CONSTRAINT services_alias_format CHECK (alias ~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$');
CREATE UNIQUE INDEX services_alias ON services (alias) WHERE alias IS NOT NULL;

-- The calls of each client definition, one row per provider name written in it.
CREATE TABLE service_calls (
    service  TEXT NOT NULL,
    version  TEXT NOT NULL,
    provider TEXT NOT NULL,
    calls    INTEGER NOT NULL CHECK (calls > 0),
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version) ON DELETE CASCADE
);
CREATE INDEX service_calls_provider ON service_calls (provider);

CREATE TABLE faults (
    service TEXT PRIMARY KEY REFERENCES services (name),
    set_by  TEXT NOT NULL,
    set_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO service_calls (service, version, provider, calls)
SELECT v.service, v.version, c.value ->> 'provider', count(*)
  FROM service_versions v
 CROSS JOIN LATERAL jsonb_array_elements(
           CASE WHEN jsonb_typeof(v.clients -> 'calls') = 'array'
                THEN v.clients -> 'calls' ELSE '[]'::jsonb END) AS c
 WHERE c.value ->> 'provider' IS NOT NULL
 GROUP BY v.service, v.version, c.value ->> 'provider';
