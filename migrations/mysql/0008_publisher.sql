-- SPDX-License-Identifier: GPL-3.0-only

-- A publication is made by a team token or by the account that imported a file (REQ-193).
ALTER TABLE publications MODIFY token_id BIGINT NULL;
ALTER TABLE publications ADD COLUMN account_id BIGINT NULL;
ALTER TABLE publications ADD CONSTRAINT publications_account
    FOREIGN KEY (account_id) REFERENCES users (id);
