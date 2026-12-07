# Architecture plan 0.1.0 (PLAN, AI notes)

Scope: REQ-007 (rewritten), REQ-015 (restated), REQ-030 (rewritten), REQ-033 to REQ-045. Decisions ADR-041 to ADR-063 in `ai-docs/architecture.md` (transport: ADR-059 to ADR-062). Human design: `docs/architecture-accounts.md`, `docs/architecture-config-page.md`, `docs/architecture-container.md`, `docs/architecture-transport.md`.

REFINE 4 (built; the plan text below is the original, these deviations are the accepted state): CSRF token derived from the session (ADR-044, not random and not stored); sign-in and registration need JSON content type and a matching `Origin` if sent (403 `csrf_failed`); TLS 1.2 code compiled in through `sqlx`, TLS 1.3 only by configuration (ADR-059); HTTP/1.1 only, 30 s header timeout also on idle kept-alive connections; new password differs from the current one (422); usernames start with a letter or digit; disabling deletes sessions at once; data pages redirect to `/config` for a forced change and are `no-store`; `/static/style.css`; `app::run` takes the input reader (ADR-063).

## Components added or changed (Rust, `src/`)

| Module | New or changed | Role |
|---|---|---|
| `model` | changed | `Username` (lowercase, `[a-z0-9._-]`, 3 to 64), `Role` enum (`untrusted`, `reader`, `writer`, `admin`) |
| `account` | new | password policy (12 to 1024 bytes, not equal to the username), Argon2id hash and verify behind a semaphore of 4 permits, dummy hash for unknown users, initial admin constants |
| `rights` | new, pure | `allows(role, right)`: `ViewData` (reader+), `ManageTeams` (writer+), `ManageUsers` (admin), `ViewSettings` (admin); no I/O, unit-tested |
| `session` | new | cookie `cb_session` read and set by hand (no cookie crate), always `Secure` (ADR-062), `cbs_` + 256 random bits, SHA-256 hash, idle and absolute expiry, CSRF checks (JSON content type, `X-CSRF-Token` digest, `Origin` host), password-change gate |
| `store` | changed | `AccountStore` trait (users, sessions, bootstrap) and `AdminStore` additions (teams overview, remove team, replace token, revoke active token); `PgStore` implements both |
| `api` | changed | `api::account` (register, session, own password) and `api::admin` (users, teams, grants, tokens, settings) under `/api/v1` |
| `web` | changed | read pages need a session of role reader+; `GET /login`, `GET /config`, `GET /static/app.js`, `GET /static/style.css` |
| `ui` | new | askama templates `login.html`, `config.html`; `static/app.js` (vanilla JS, `include_str!`) |
| `admin` | changed | CLI `admin user list|role|enable|disable|set-password` (password on stdin), `admin team remove` |
| `app` | changed | start-up order: transport check, then migrations, then bootstrap of the initial admin, then bind and serve (`transport`); no sign-in refusal rules here |
| `config` | changed | `CONTRACTBROKER_LISTEN` (default `127.0.0.1:8080`), `CONTRACTBROKER_TLS_CERT` and `CONTRACTBROKER_TLS_KEY` (both or neither); `CONTRACTBROKER_SECURE_COOKIES` is not added (ADR-062) |
| `transport` | new | listen mode (HTTPS with certificate and key; plain only on a numeric loopback address, ADR-060), PEM loading with `rustls-pki-types`, key mode check on Unix, TLS 1.3 `rustls` configuration (`ring`), accept loop on `hyper-util` with 10 s handshake timeout and 1024 connections, HSTS layer in HTTPS mode, graceful stop; no per-request peer check (ADR-059 to ADR-061) |

Dependency direction: `model`, `rights` and `transport`'s address check at the bottom; `transport` does not know `store`; `account` uses `model`; `session` uses `store`, `account`, `rights`; `api` and `web` use `session`; `app` wires everything. `rights` never imports I/O.

## Request flow of a session write (`api::admin`, `api::account` for own password)

1. Read the cookie, hash it, load session, user and role in one query (`sessions` join `users`).
2. Refuse: no or unknown session, expired (idle over 30 min or absolute over 12 h), disabled user: 401 `unauthenticated`. Touch `last_seen_at` only when older than 60 s.
3. CSRF: `Content-Type: application/json`; `X-CSRF-Token` digest equals `csrf_hash` (compared with `==` on digests, ADR-044); `Origin` absent or its host equals `Host`. Failure: 403 `csrf_failed`.
4. Password gate: `must_change_password` true and route not in {`GET /api/v1/session`, `PUT /api/v1/session/password`, `DELETE /api/v1/session`}: 403 `password_change_required`.
5. `rights::allows(role, right)`: else 403 `forbidden`.
6. Read the body with the limit of the route (16 KiB admin, 4 KiB unauthenticated account routes), parse, validate names with `model`/`account`.
7. Store call in one transaction; log `info` with actor, action and target only (never a password, token or session id).
8. Respond JSON; `Cache-Control: no-store` on session and token responses.

## Data model (migration `migrations/0002_accounts.sql`, new file, 0001 unchanged)

```
CREATE TABLE users (
  id BIGSERIAL PRIMARY KEY,
  username TEXT NOT NULL UNIQUE CHECK (username ~ '^[a-z0-9._-]{3,64}$'),
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('untrusted','reader','writer','admin')),
  disabled BOOLEAN NOT NULL DEFAULT FALSE,
  must_change_password BOOLEAN NOT NULL DEFAULT FALSE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE sessions (
  id BIGSERIAL PRIMARY KEY,
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  token_hash BYTEA NOT NULL UNIQUE,
  csrf_hash BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user ON sessions(user_id);
ALTER TABLE teams ADD COLUMN removed_at TIMESTAMPTZ NULL;
```
`api_tokens`, `publications`, `deployments`, `verification_runs` unchanged.

## Store operations

AccountStore: `create_user` (conflict on name), `user_by_name`, `list_users`, `set_role` and `set_disabled` (last enabled admin guard in the same transaction, `SELECT ... FOR UPDATE` on enabled admins), `set_password(name, hash, must_change)` (deletes that user's sessions), `change_own_password` (deletes the other sessions, keeps the current), `create_session`, `session_by_token_hash` (joined), `touch_session`, `delete_session`, `purge_expired`, `bootstrap_admin(hash)` (`pg_advisory_xact_lock(<const>)`, insert `admin`/`password` with `must_change_password` only if no admin row).

AdminStore additions: `teams_overview` (name, removed, services, active token id and creation time, never the token), `remove_team` (one transaction: revoke active token, delete grants, set `removed_at`; name stays reserved), `replace_token(team, hash)` (one transaction: revoke active, insert new; returns id), `revoke_active_token(team)`.

## Ordered implementation steps for the Principal Engineer

1. Add `argon2` 0.6.0 (MIT OR Apache-2.0, MSRV 1.85). Check with `cargo tree` that `password-hash` comes with it and that the lockfile builds on the project's toolchain. Salt: 16 bytes from `rand::SysRng`, encoded with `password_hash::SaltString` (re-exported by argon2 if available, else add `password-hash` with the same version).
2. `model`: `Username`, `Role`, tests (valid, uppercase folded, length, forbidden characters).
3. `rights` (pure) and its unit tests: the full role x right matrix (REQ-036).
4. `account`: policy (12 characters, at most 1024 bytes, not the username), hash and verify with the semaphore, dummy hash; unit tests (REQ-034).
5. Migration `0002_accounts.sql`; `AccountStore` and `PgStore` implementation; `AdminStore` additions; integration tests with testcontainers (REQ-033, REQ-035, REQ-037, REQ-038, REQ-030 replace and revoke).
6. `app`: bootstrap of the initial admin, tests that it runs once and never again (REQ-038).
7. `session`: cookie, hash, expiry, CSRF, password gate; unit tests (no session, expired, disabled, CSRF missing or wrong, Origin mismatch, gate) (REQ-034, REQ-040).
8. `api::account`: register (untrusted, 201, 409 on a taken name), sign-in (same 401 for unknown, wrong or disabled; new session and CSRF token, old session replaced), sign-out, own password change, new session on sign-in; tests (REQ-033, REQ-034).
9. `api::admin`: users (role, disable, admin reset with must-change), teams (create, remove, grant, revoke grant), tokens (issue or replace, revoke, shown once, `no-store`), settings (admin); tests with one case per role (REQ-035, REQ-036, REQ-039, REQ-040, REQ-030).
10. `web`: gate of the read pages (no session: 303 to `/login`; untrusted: 403 page; reader+: page), login and config pages with CSP, static assets; tests for escaping, headers, redirects (REQ-007).
11. `static/app.js` and `ui` templates: login form, account panel, admin sections shown by role; text only (`textContent`, no `innerHTML` with server data); no inline script; no automated JS test in 0.1.0 (risk, see Future work).
12. CLI: `admin user ...`, `admin team remove`; tests through the library (REQ-035, REQ-037, REQ-039 CLI kept).
13. `transport` (ADR-059 to ADR-062), used by `app` and `config`:
    a. `config`: parse `CONTRACTBROKER_LISTEN` as `SocketAddr` (IP literal; `localhost` refused with a message); TLS pair rule (both or neither); `Cookie` flags need no setting.
    b. address rule: plain mode only if `ip().is_loopback()` (`127.0.0.0/8`, `::1`); `::ffff:127.0.0.1` refused; start-up stops before any database call.
    c. certificate loader: `rustls-pki-types` PEM (chain, then key PKCS#8, PKCS#1 or SEC1); key mode check on Unix (`mode & 0o077 == 0`, refusal names the file and the fix); `rustls::ServerConfig` with `builder_with_provider(ring)`, `with_protocol_versions(&[&TLS13])`, `with_no_client_auth`, `with_single_cert` (key and certificate match checked here).
    d. accept loop: `tokio::net::TcpListener`; semaphore of 1024 permits; `tokio-rustls` handshake under `tokio::time::timeout(10 s)`; `hyper-util` `server::conn::auto::Builder` serving the axum router (`TowerToHyperService`); plain mode skips TLS; graceful stop on SIGINT and SIGTERM (10 s).
    e. HSTS middleware (`Strict-Transport-Security: max-age=31536000`) added only in HTTPS mode; the session cookie always gets `Secure` in `session` (ADR-062).
    f. tests (feature coverage REQ-043, REQ-044, REQ-045): address rules (accepted and refused lists, see the architecture-transport test list); certificate errors (missing file, invalid PEM, mismatched key, group-readable key on Unix, each with a message naming the file); an in-process HTTPS test with an `rcgen` 0.14.10 certificate (dev-dependency only) and a `tokio-rustls` client trusting it: TLS 1.3 succeeds with HSTS; TLS 1.2-only client refused; plain HTTP to the TLS port refused; plain mode serves on loopback without HSTS; sign-in response has `Secure` (session test).
    g. check: `cargo tree -i rustls` shows one `rustls` 0.23 with `ring`, no `aws-lc-rs`; `tls12` feature absent (verify at coding time).
14. `Dockerfile`, `.dockerignore` (whitelist: Cargo files, build.rs, src, migrations, templates, static; no `*.pem`, `*.crt` or `*.key` can match); `ENV CONTRACTBROKER_LISTEN=0.0.0.0:8443`, `ENV CONTRACTBROKER_TLS_CERT=/run/contract-broker/tls/tls.crt`, `ENV CONTRACTBROKER_TLS_KEY=/run/contract-broker/tls/tls.key`, `EXPOSE 8443`, `ENTRYPOINT` the binary, `CMD serve`, non-root runtime; one test reads the Dockerfile and asserts these lines, no `COPY` of a certificate or key, no secret, no `ADD` of a URL (REQ-041, REQ-044).
15. `.github/workflows/build.yml`: job `container` on tags `v*`, `needs: [check]`, `permissions: contents: read, packages: write` on that job only, pinned action SHAs, `docker/login-action` to `ghcr.io`, `docker/metadata-action` (`type=semver,pattern={{version}}`, `type=raw,value=latest`), `docker/build-push-action` with `push: true`, `linux/amd64`. A test reads the workflow file and asserts the job, the registry and the tags; if the test is not written, REQ-042 stays planned.
16. Run the quality suite once at the end (Principal Engineer). Remark: the GitHub package defaults to private for a new GHCR package (assumption to verify): the owner sets it public once after the first push.

## Test plan (feature coverage: one `// covers:` test per implemented REQ)

- REQ-033: register creates `untrusted`, no rights; taken name refused.
- REQ-034: hash verify, policy; change own password revokes other sessions; reset revokes all sessions.
- REQ-035: only admin changes roles; disabled user cannot sign in.
- REQ-036: rights matrix (pure) and API per role.
- REQ-037: last enabled admin cannot be demoted or disabled (API and CLI).
- REQ-038: initial account `admin` / `password` created once with the flag; the flag forces the change before other calls; the start-up log does not print the password.
- REQ-043: with a certificate and key, every route answers over HTTPS only; no plain listener exists in that mode (transport tests).
- REQ-044: without them, plain HTTP only on a loopback address; any other address refused at start-up; no self-signed certificate; tests of the address and certificate rules.
- REQ-045: credentials only over HTTPS or on loopback; `Secure` on the session cookie (session test); plugin opt-in stays (REQ-015 test, existing).
- REQ-039: config page covers users, teams, tokens, grants, settings (API tests).
- REQ-040: each role refused on every action outside its rights; page hides only as a convenience.
- REQ-041: Dockerfile test. REQ-042: workflow test or stays planned.
- REQ-007 rewritten: page needs reader+; REQ-030: issue shown once, replace atomic, revoke refused at once.

## Non-functional targets for 0.1.0 (not measured; to check at release)

- Sign-in p95 under 300 ms on the reference 2-vCPU server (Argon2id default cost, about 19 MiB per hash).
- At most 4 concurrent hashes; extra sign-ins wait (no error).
- Session check: one indexed query per request; `last_seen_at` written at most once a minute.
- Image: multi-stage build; target under 60 MB compressed (assumption).
- TLS handshake p95 under 20 ms on the reference server (assumption); handshake timeout 10 s; 1024 open connections at most; TLS 1.3 only.

## Risks (for Future work)

- No login rate limit in 0.1.0: brute force limited only by Argon2 cost and the semaphore (business future work).
- Open registration and username enumeration on register (409) are accepted, as the business decided (registration open); a rate limit later.
- Transport (ADR-059 to ADR-062): Safari may refuse the `Secure` cookie over plain loopback HTTP (verify at release); renewal by restart; TLS 1.3 only; HSTS one year; the JDK trust store decides which broker certificates the plugin accepts; the key-mode rule may refuse Docker Desktop mounts.
- Initial `admin` / `password` open to the first visitor until changed (accepted by the user, ADR-048).
- JavaScript page without an automated test (only the API is tested); manual browser check at release.
- Admin reset sets a temporary password chosen by the admin: the password is known to the admin (documented).
- GHCR visibility and the `latest` tag moving at each `v*` tag (always the newest pushed tag).
- Base image pinned by tag, not digest (digest pinning later; the planner cannot verify digests).
- Custom roles, audit log, SSO, 2FA: business future work, unchanged.
