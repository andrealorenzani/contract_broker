-- SHA-256 of the canonical form of each stored definition (REQ-159). Absent for what was
-- published before: computed at its next publication.
ALTER TABLE service_versions ADD COLUMN endpoints_sha256 CHAR(64);
ALTER TABLE service_versions ADD COLUMN clients_sha256 CHAR(64);
ALTER TABLE external_swaggers ADD COLUMN sha256 CHAR(64);
