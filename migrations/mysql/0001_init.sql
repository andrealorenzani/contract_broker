-- SPDX-License-Identifier: GPL-3.0-only

-- Times are microseconds since 1970 (UTC); documents are JSON text.
CREATE TABLE locks (name VARCHAR(40) PRIMARY KEY) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;
INSERT INTO locks (name) VALUES ('namespace'), ('bootstrap');

CREATE TABLE teams (
    id         BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name       VARCHAR(100) NOT NULL UNIQUE,
    removed_at BIGINT
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE team_services (
    team_id BIGINT NOT NULL,
    service VARCHAR(100) NOT NULL,
    PRIMARY KEY (team_id, service),
    FOREIGN KEY (team_id) REFERENCES teams (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE api_tokens (
    id         BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    team_id    BIGINT NOT NULL,
    token_hash VARBINARY(64) NOT NULL UNIQUE,
    created_at BIGINT NOT NULL,
    revoked_at BIGINT,
    FOREIGN KEY (team_id) REFERENCES teams (id),
    -- One active write token per team: MySQL has no partial index.
    active_team_id BIGINT GENERATED ALWAYS AS (CASE WHEN revoked_at IS NULL THEN team_id END) VIRTUAL,
    UNIQUE KEY api_tokens_active (active_team_id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE services (
    name       VARCHAR(100) PRIMARY KEY,
    alias      VARCHAR(100) UNIQUE,
    created_at BIGINT NOT NULL
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE service_versions (
    seq BIGINT NOT NULL AUTO_INCREMENT UNIQUE,
    service      VARCHAR(100) NOT NULL,
    version      VARCHAR(128) NOT NULL,
    created_at   BIGINT NOT NULL,
    endpoints    LONGTEXT,
    clients      LONGTEXT,
    endpoints_at BIGINT,
    clients_at   BIGINT,
    PRIMARY KEY (service, version),
    FOREIGN KEY (service) REFERENCES services (name)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE external_swaggers (
    service    VARCHAR(100) NOT NULL,
    version    VARCHAR(128) NOT NULL,
    provider   VARCHAR(100) NOT NULL,
    document   LONGTEXT NOT NULL,
    updated_at BIGINT NOT NULL,
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE publications (
    id           BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    service      VARCHAR(100) NOT NULL,
    version      VARCHAR(128) NOT NULL,
    kind         VARCHAR(40) NOT NULL CHECK (kind IN ('endpoints', 'clients', 'external_swagger')),
    provider     VARCHAR(100),
    token_id     BIGINT NOT NULL,
    published_at BIGINT NOT NULL,
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE deployments (
    service     VARCHAR(100) NOT NULL,
    environment VARCHAR(100) NOT NULL,
    version     VARCHAR(128) NOT NULL,
    deployed_at BIGINT NOT NULL,
    token_id    BIGINT NOT NULL,
    PRIMARY KEY (service, environment),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE verification_runs (
    id          BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    service     VARCHAR(100) NOT NULL,
    version     VARCHAR(128) NOT NULL,
    environment VARCHAR(100) NOT NULL,
    outcome     VARCHAR(40) NOT NULL CHECK (outcome IN ('pass', 'warn', 'fail')),
    created_at  BIGINT NOT NULL,
    token_id    BIGINT NOT NULL,
    FOREIGN KEY (service) REFERENCES services (name),
    FOREIGN KEY (token_id) REFERENCES api_tokens (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE INDEX verification_runs_service ON verification_runs (service, id);

CREATE TABLE verification_findings (
    id                  BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    run_id              BIGINT NOT NULL,
    check_name          VARCHAR(40) NOT NULL,
    status              VARCHAR(40) NOT NULL CHECK (status IN ('pass', 'warn', 'fail')),
    consumer            TEXT,
    provider            TEXT,
    call_text           TEXT,
    counterpart_version TEXT,
    message             LONGTEXT NOT NULL,
    FOREIGN KEY (run_id) REFERENCES verification_runs (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE INDEX verification_findings_run ON verification_findings (run_id);

CREATE TABLE users (
    id                   BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    username             VARCHAR(64) NOT NULL UNIQUE,
    password_hash        VARCHAR(255) NOT NULL,
    role                 VARCHAR(40) NOT NULL CHECK (role IN ('untrusted', 'reader', 'writer', 'admin')),
    disabled             BOOLEAN NOT NULL DEFAULT FALSE,
    must_change_password BOOLEAN NOT NULL DEFAULT FALSE,
    created_at           BIGINT NOT NULL
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE sessions (
    id           BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id      BIGINT NOT NULL,
    token_hash   VARBINARY(64) NOT NULL UNIQUE,
    csrf_hash    VARBINARY(64) NOT NULL,
    last_seen_at BIGINT NOT NULL,
    expires_at   BIGINT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users (id)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE service_calls (
    service  VARCHAR(100) NOT NULL,
    version  VARCHAR(128) NOT NULL,
    provider VARCHAR(100) NOT NULL,
    calls    BIGINT NOT NULL CHECK (calls > 0),
    severity VARCHAR(40) NOT NULL CHECK (severity IN ('WARNING', 'HIGH', 'CRITICAL')),
    details  LONGTEXT NOT NULL,
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE INDEX service_calls_provider ON service_calls (provider);

CREATE TABLE faults (
    service VARCHAR(100) PRIMARY KEY,
    set_by  VARCHAR(200) NOT NULL,
    set_at  BIGINT NOT NULL,
    FOREIGN KEY (service) REFERENCES services (name)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE TABLE fault_events (
    id         VARCHAR(40) PRIMARY KEY,
    service    VARCHAR(100) NOT NULL,
    kind       VARCHAR(40) NOT NULL CHECK (kind IN ('set', 'clear', 'outage')),
    actor_type VARCHAR(40) NOT NULL CHECK (actor_type IN ('team', 'account', 'operator')),
    actor      VARCHAR(100) NOT NULL,
    at         BIGINT NOT NULL,
    severity   VARCHAR(40),
    affected   LONGTEXT
) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_bin;

CREATE INDEX fault_events_service ON fault_events (service, id);
