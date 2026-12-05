-- SPDX-License-Identifier: GPL-3.0-only

-- Times are microseconds since 1970 (UTC); documents are JSON text.
CREATE TABLE locks (name TEXT PRIMARY KEY);
INSERT INTO locks (name) VALUES ('namespace'), ('bootstrap');

CREATE TABLE teams (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    removed_at INTEGER
);

CREATE TABLE team_services (
    team_id INTEGER NOT NULL,
    service TEXT NOT NULL,
    PRIMARY KEY (team_id, service),
    FOREIGN KEY (team_id) REFERENCES teams (id)
);

CREATE TABLE api_tokens (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    team_id    INTEGER NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    revoked_at INTEGER,
    FOREIGN KEY (team_id) REFERENCES teams (id)
);

-- One active write token per team.
CREATE UNIQUE INDEX api_tokens_active ON api_tokens (team_id) WHERE revoked_at IS NULL;

CREATE TABLE services (
    name       TEXT PRIMARY KEY,
    alias      TEXT UNIQUE,
    created_at INTEGER NOT NULL
);

CREATE TABLE service_versions (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    service      TEXT NOT NULL,
    version      TEXT NOT NULL,
    created_at   INTEGER NOT NULL,
    endpoints    TEXT,
    clients      TEXT,
    endpoints_at INTEGER,
    clients_at   INTEGER,
    UNIQUE (service, version),
    FOREIGN KEY (service) REFERENCES services (name)
);

CREATE TABLE external_swaggers (
    service    TEXT NOT NULL,
    version    TEXT NOT NULL,
    provider   TEXT NOT NULL,
    document   TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
);

CREATE TABLE publications (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    service      TEXT NOT NULL,
    version      TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('endpoints', 'clients', 'external_swagger')),
    provider     TEXT,
    token_id     INTEGER NOT NULL,
    published_at INTEGER NOT NULL,
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
);

CREATE TABLE deployments (
    service     TEXT NOT NULL,
    environment TEXT NOT NULL,
    version     TEXT NOT NULL,
    deployed_at INTEGER NOT NULL,
    token_id    INTEGER NOT NULL,
    PRIMARY KEY (service, environment),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
);

CREATE TABLE verification_runs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    service     TEXT NOT NULL,
    version     TEXT NOT NULL,
    environment TEXT NOT NULL,
    outcome     TEXT NOT NULL CHECK (outcome IN ('pass', 'warn', 'fail')),
    created_at  INTEGER NOT NULL,
    token_id    INTEGER NOT NULL,
    FOREIGN KEY (service) REFERENCES services (name),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
);

CREATE INDEX verification_runs_service ON verification_runs (service, id);

CREATE TABLE verification_findings (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id              INTEGER NOT NULL,
    check_name          TEXT NOT NULL,
    status              TEXT NOT NULL CHECK (status IN ('pass', 'warn', 'fail')),
    consumer            TEXT,
    provider            TEXT,
    call_text           TEXT,
    counterpart_version TEXT,
    message             TEXT NOT NULL,
    FOREIGN KEY (run_id) REFERENCES verification_runs (id)
);

CREATE INDEX verification_findings_run ON verification_findings (run_id);

CREATE TABLE users (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    username             TEXT NOT NULL UNIQUE,
    password_hash        TEXT NOT NULL,
    role                 TEXT NOT NULL CHECK (role IN ('untrusted', 'reader', 'writer', 'admin')),
    disabled             BOOLEAN NOT NULL DEFAULT FALSE,
    must_change_password BOOLEAN NOT NULL DEFAULT FALSE,
    created_at           INTEGER NOT NULL
);

CREATE TABLE sessions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id      INTEGER NOT NULL,
    token_hash   BLOB NOT NULL UNIQUE,
    csrf_hash    BLOB NOT NULL,
    last_seen_at INTEGER NOT NULL,
    expires_at   INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users (id)
);

CREATE TABLE service_calls (
    service  TEXT NOT NULL,
    version  TEXT NOT NULL,
    provider TEXT NOT NULL,
    calls    INTEGER NOT NULL CHECK (calls > 0),
    severity TEXT NOT NULL CHECK (severity IN ('WARNING', 'HIGH', 'CRITICAL')),
    details  TEXT NOT NULL,
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
);

CREATE INDEX service_calls_provider ON service_calls (provider);

CREATE TABLE faults (
    service TEXT PRIMARY KEY,
    set_by  TEXT NOT NULL,
    set_at  INTEGER NOT NULL,
    FOREIGN KEY (service) REFERENCES services (name)
);

CREATE TABLE fault_events (
    id         TEXT PRIMARY KEY,
    service    TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('set', 'clear', 'outage')),
    actor_type TEXT NOT NULL CHECK (actor_type IN ('team', 'account', 'operator')),
    actor      TEXT NOT NULL,
    at         INTEGER NOT NULL,
    severity   TEXT,
    affected   TEXT
);

CREATE INDEX fault_events_service ON fault_events (service, id);
