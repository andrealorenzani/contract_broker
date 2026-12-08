-- A faulty service says what is wrong and how bad it is. Marks made before are HIGH.
ALTER TABLE faults ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE faults ADD COLUMN severity TEXT NOT NULL DEFAULT 'HIGH'
    CHECK (severity IN ('WARNING', 'HIGH', 'CRITICAL'));
