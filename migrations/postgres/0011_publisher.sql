-- SPDX-License-Identifier: GPL-3.0-only

-- A publication is made by a team token or by the account that imported a file (REQ-193).
ALTER TABLE publications ALTER COLUMN token_id DROP NOT NULL;
ALTER TABLE publications ADD COLUMN account_id BIGINT REFERENCES users (id);
ALTER TABLE publications ADD CONSTRAINT publications_publisher
    CHECK ((token_id IS NULL) <> (account_id IS NULL));
