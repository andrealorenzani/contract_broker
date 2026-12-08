-- SPDX-License-Identifier: GPL-3.0-only

-- A publication is made by a team token or by the account that imported a file (REQ-193).
-- SQLite cannot make a column optional: the table is copied. Nothing refers to it.
CREATE TABLE publications_new (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    service      TEXT NOT NULL,
    version      TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('endpoints', 'clients', 'external_swagger')),
    provider     TEXT,
    token_id     INTEGER,
    account_id   INTEGER,
    published_at INTEGER NOT NULL,
    CHECK ((token_id IS NULL) <> (account_id IS NULL)),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id),
    FOREIGN KEY (account_id) REFERENCES users (id)
);
INSERT INTO publications_new (id, service, version, kind, provider, token_id, published_at)
SELECT id, service, version, kind, provider, token_id, published_at FROM publications;
DROP TABLE publications;
ALTER TABLE publications_new RENAME TO publications;
