-- A faulty service says what is wrong and how bad it is. Marks made before are HIGH.
ALTER TABLE faults
    ADD COLUMN description VARCHAR(500) NOT NULL DEFAULT '',
    ADD COLUMN severity VARCHAR(40) NOT NULL DEFAULT 'HIGH'
        CHECK (severity IN ('WARNING', 'HIGH', 'CRITICAL'));
