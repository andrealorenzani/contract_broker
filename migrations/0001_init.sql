-- SPDX-License-Identifier: GPL-3.0-only
CREATE TABLE teams (
    id   BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE team_services (
    team_id BIGINT NOT NULL REFERENCES teams (id) ON DELETE CASCADE,
    service TEXT NOT NULL,
    PRIMARY KEY (team_id, service)
);

CREATE TABLE api_tokens (
    id         BIGSERIAL PRIMARY KEY,
    team_id    BIGINT NOT NULL REFERENCES teams (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ
);

-- One active write token per team.
CREATE UNIQUE INDEX api_tokens_active ON api_tokens (team_id) WHERE revoked_at IS NULL;

CREATE TABLE services (
    name       TEXT PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE service_versions (
    service      TEXT NOT NULL REFERENCES services (name),
    version      TEXT NOT NULL,
    seq          BIGSERIAL NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    endpoints    JSONB,
    clients      JSONB,
    endpoints_at TIMESTAMPTZ,
    clients_at   TIMESTAMPTZ,
    PRIMARY KEY (service, version)
);

CREATE TABLE external_swaggers (
    service    TEXT NOT NULL,
    version    TEXT NOT NULL,
    provider   TEXT NOT NULL,
    document   JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (service, version, provider),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
);

CREATE TABLE publications (
    id           BIGSERIAL PRIMARY KEY,
    service      TEXT NOT NULL,
    version      TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('endpoints', 'clients', 'external_swagger')),
    provider     TEXT,
    token_id     BIGINT NOT NULL REFERENCES api_tokens (id),
    published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
);

CREATE TABLE deployments (
    service     TEXT NOT NULL,
    environment TEXT NOT NULL,
    version     TEXT NOT NULL,
    deployed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    token_id    BIGINT NOT NULL REFERENCES api_tokens (id),
    PRIMARY KEY (service, environment),
    FOREIGN KEY (service, version) REFERENCES service_versions (service, version)
);

CREATE TABLE verification_runs (
    id          BIGSERIAL PRIMARY KEY,
    service     TEXT NOT NULL REFERENCES services (name),
    version     TEXT NOT NULL,
    environment TEXT NOT NULL,
    outcome     TEXT NOT NULL CHECK (outcome IN ('pass', 'warn', 'fail')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    token_id    BIGINT NOT NULL REFERENCES api_tokens (id)
);

CREATE INDEX verification_runs_service ON verification_runs (service, id DESC);

CREATE TABLE verification_findings (
    id                  BIGSERIAL PRIMARY KEY,
    run_id              BIGINT NOT NULL REFERENCES verification_runs (id) ON DELETE CASCADE,
    check_name          TEXT NOT NULL,
    status              TEXT NOT NULL CHECK (status IN ('pass', 'warn', 'fail')),
    consumer            TEXT,
    provider            TEXT,
    call                TEXT,
    counterpart_version TEXT,
    message             TEXT NOT NULL
);

CREATE INDEX verification_findings_run ON verification_findings (run_id);
