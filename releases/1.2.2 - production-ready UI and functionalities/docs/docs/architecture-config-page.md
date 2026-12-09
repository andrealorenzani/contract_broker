# Architecture: configuration page and admin API (0.1.0)

Business rules: [configuration page](business-ui.md). Accounts and roles: [architecture of accounts](architecture-accounts.md).

## Pages

- `GET /login`: sign-in form (public).
- `GET /config`: the configuration page, one HTML document with `static/app.js`. Each section is shown only when the role has the right; `untrusted` sees the account panel only.
- `/` and `/services/{service}` (read pages, REQ-007): need a session of role `reader`, `writer` or `admin`. No session redirects to `/login` (303); `untrusted` gets a 403 page that says the account has no role yet. An account that must change its password is redirected (303) to `/config`. The data pages send `Cache-Control: no-store`.
- `GET /static/app.js`, `GET /static/style.css`: embedded in the binary (`include_str!`), cached one hour.

The page is plain HTML with one vanilla JavaScript file (no framework, no build step). It calls the JSON API below. The read pages keep working without JavaScript; from 0.6.0 they load one script, `static/splash.js`, for the splash screen (ADR-156, [splash](architecture-splash.md)). Page text comes from the API with `textContent`; no server data is put in `innerHTML`.

Headers of the pages: `Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`; `Strict-Transport-Security` in HTTPS mode; `Cache-Control: no-store` on `/login`, `/config` and the data pages.

## JSON API (base `/api/v1`, session cookie, no bearer token)

Writes need the session cookie, `Content-Type: application/json` and the header `X-CSRF-Token` (the value returned at sign-in and by `GET /api/v1/session`). Sign-in and registration have no session yet: they need the content type and, when an `Origin` is sent, one whose host matches `Host`; otherwise 403 `csrf_failed`. Sign-out needs the content type too.

The CSRF token is not random: it is `base64url(SHA-256("contract-broker csrf:" + session token))`. Only the session's digest is stored, so the token is recomputed from the cookie and compared as a digest.

Account and session (any caller):

- `POST /accounts` `{username, password}`: register, 201 (role `untrusted`). Body at most 4 KiB.
- `POST /session` `{username, password}`: sign in, 200 with `{username, role, must_change_password, csrf_token}` and the cookie. Body at most 4 KiB.
- `GET /session`: the current account and its CSRF token, 401 without a session.
- `DELETE /session`: sign out, 204.
- `PUT /session/password` `{current, new}`: change own password, 204; the other sessions end. A new password equal to the current one is 422 `invalid`.

Administration (session, CSRF, rights as in [accounts](architecture-accounts.md)):

- `GET /admin/users` (admin); `PUT /admin/users/{name}/role` `{role}` (admin); `PUT /admin/users/{name}/disabled` `{disabled}` (admin; disabling deletes the account's sessions at once); `PUT /admin/users/{name}/password` `{password}` temporary password (admin).
- `GET /admin/teams` (writer): teams with services, active token id and creation time, removed teams marked; never a token.
- `POST /admin/teams` `{name}` (writer), 201; `DELETE /admin/teams/{team}` (writer): removes the team (its active token is revoked at once, its services are deleted with their data, the name stays reserved (ADR-113, REQ-081)), 204; `PUT /admin/services/{service}/team` `{team}` (admin, CSRF): assigns a service to another team, 204 (ADR-114, REQ-082).
- Removed in 0.4.0: the grant routes (ADR-102). A team owns the services it registered ([teams](architecture-teams.md)).
- `POST /admin/teams/{team}/token` (writer): issue a token; if the team has an active one it is replaced in the same transaction. 201 with `{token}`, shown once, `Cache-Control: no-store`.
- `DELETE /admin/teams/{team}/token` (writer): revoke the active token, 204; the next request with it gets 401 (REQ-030).
- `GET /admin/settings` (admin): all settings (0.4.0: editable in five sections, see [UI](architecture-ui.md)): listen address, transport mode (HTTPS or plain loopback), certificate file path (never the key), body limit, pool size, request timeout, database host and database name. Never the database user, password or any token.

Errors use the broker's JSON form `{"error", "message"}`: 401 `unauthenticated` or `invalid_credentials`, 403 `forbidden`, `password_change_required` or `csrf_failed`, 404 unknown user, team or service, 409 `conflict`, 413 `too_large`, 422 `invalid` (name, password policy, or a new password equal to the current one).

## Rights

The rights are decided only by `rights::allows(role, right)`; every handler calls it. The page hides what the role may not do, but that is never the protection (REQ-040).

| Right | untrusted | reader | writer | admin |
|---|---|---|---|---|
| own account, own password | yes | yes | yes | yes |
| view broker data on the web page | no | yes | yes | yes |
| manage teams, write tokens | no | no | yes | yes |
| manage users and roles, reset passwords | no | no | no | yes |
| view settings | no | no | no | yes |

## Start-up settings

Set in the environment (`CONTRACTBROKER_*`, see [broker](architecture-broker.md)); the page shows them read-only. Changing them needs a restart. The transport settings are `CONTRACTBROKER_LISTEN`, `CONTRACTBROKER_TLS_CERT` and `CONTRACTBROKER_TLS_KEY` ([transport](architecture-transport.md)); the session cookie is always `Secure` (ADR-062), so there is no setting for it.

## Command line (kept)

`contract_broker admin team add|remove`, `admin service assign <service> <team>`, `admin token issue|revoke|list` (`admin team revoke` removed, departure ADR-119: a token is revoked with `admin token revoke`), `admin user list|role|enable|disable|set-password`. `set-password` reads the password from standard input, never from the arguments; the password it sets is temporary. The same store rules apply, so the last administrator cannot be lost. `app::run` takes the input as a reader (standard input in `main`), so the tests run `set-password` without a process.

## Decisions

- **JavaScript on the configuration page** (ADR-045): the business asks for a page that calls the broker's API. Vanilla JavaScript keeps one API for the page and the operator's tools, and needs no build chain. The read pages stay without JavaScript.
- **One administrative API under `/api/v1/admin`, session-protected** (ADR-046, supersedes the 0.0.1 "no administrator HTTP API" for these routes; the command line stays).
- **CSRF defence in depth**: `SameSite=Strict` cookie, JSON content type (a cross-site form cannot send it), a token derived from the session in a header, and an `Origin` host check (ADR-044).
- **Replace token in one transaction** (ADR-052): no moment without an active token, and the database refuses two active tokens (ADR-036).
- **Remove team is soft** (ADR-051): the record stays for the audit trail of the publications and runs.
- **Read-only settings** (business decision): the page does not write the environment.

## Known limitations

- Changes take effect at once; there is no review step (business).
- The page has no automated JavaScript test in 0.1.0; the API behind it is tested.
