# Architecture: interface menu, pages and filters (0.4.0)

Business rules: [interface](business-ui.md) (REQ-073 to REQ-079), [map](business-map.md) (REQ-074, REQ-075, REQ-077), [API page](business-map.md) (REQ-076, REQ-077). The page technology is unchanged: one vanilla JavaScript file `static/app.js`, no framework, text with `textContent` (see [configuration page](architecture-config-page.md)).

## Menu

- Left to right: `Teams` (a dropdown of the team names, rendered by the server in each page for signed-in readers; `GET /api/v1/teams` serves the same list to other clients: departure, ADR-119), `Map`, `API`, `History` (kept, departure, ADR-119), `Configuration`. `Teams`, `Map`, `API` and `History` need a session of role reader or higher.
- Right: the signed-in user name, a link to `/account` (REQ-079). The account page is open to every signed-in account, including `untrusted`.

## Pages

| Page | Route | Content | Who |
|---|---|---|---|
| Teams | `/teams` | the teams and their service counts | reader and higher |
| Team | `/teams/{team}` | the team name and its services (latest version, link to the service page) | reader and higher |
| Map | `/map` | services grouped per team, with filters; faults marked in the side panel (departure, ADR-119) | reader and higher |
| History | `/history` | outage and broken-contract history (0.3.0, REQ-069, REQ-070) | reader and higher |
| API | `/api` | endpoint definitions with filters | reader and higher |
| Configuration | `/config` | five full-width sections, see below | by section (REQ-040) |
| Account | `/account` | user name, role, change-password form | any signed-in account |

The forced password change (ADR-049) now redirects to `/account`, not `/config` (ADR-110).

## Configuration sections (REQ-078)

Each section is a full-width panel; it is shown only when the role allows it:

1. **Create teams** (writer, admin): create a team; issue, revoke or replace its write token (shown once); remove a team (writer, admin; the page asks for the team name typed again, ADR-120; its services are deleted, REQ-081). Services are not set here (ownership by registration). An administrator assigns a service to another team on the team page (REQ-082, `PUT /api/v1/admin/services/{service}/team`, [removal](architecture-removal.md)).
2. **Create users** (admin): create an account with a role and a temporary password, which must be changed at its first sign-in (`POST /api/v1/admin/users`, ADR-111); list users, change role, disable, reset password.
3. **Running settings** (admin): body limit, pool size, request timeout. Saved to the settings file; applied at the next start (`PUT /api/v1/admin/settings/running`).
4. **Database** (admin): the set-up of REQ-047 with its connection test; a change takes effect at once (existing routes, ADR-068).
5. **Start-up settings** (admin): listen address, certificate and key files, loopback plain HTTP address for token calls (`127.0.0.1` only, ADR-169). Validated by the start-up checks before save; applied at the next start (`PUT /api/v1/admin/settings/startup`).

## Map (REQ-074, REQ-075, REQ-077)

- Data: `GET /api/v1/map` (existing) with the `team` of each service (ADR-107).
- Layout: one group circle per team, its services placed inside; unowned services in a group `No team`; lines between services of different groups are kept.
- Filters, all on the client: status (`Faulty`, `Impacted` = red or yellow notification, `Healthy` = neither) match when any selected status applies; the team dropdown and the name search narrow the result further. The page writes which filters are on.
- A click on a service opens `/teams?service=<name>#service-<name>`.
- Marking a service faulty or clearing it is done in the map's side panel (REQ-056; departure, ADR-119).

## API page (REQ-076, REQ-077)

- Route `GET /api/v1/endpoints?service=&team=&method=&path=&version=` (open read, ADR-108). Each row: service, team, version, HTTP method, path, operation summary, and the link to `/api/v1/services/{service}/versions/{version}/endpoints` (the full OpenAPI document).
- Filters combine: service (exact), team (exact), method (exact, one of the HTTP methods), path (case-insensitive substring), version (exact; default: the latest version of each service).
- Answer: at most 1000 rows ordered by service, path, method, with `truncated` true when more match. An unknown service or team gives an empty list (200).
- Page filters are the same as the API filters; the page reads the query string, so the map link sets the service filter.

## Account page (REQ-079)

- Shows user name and role; the change-password form calls `PUT /api/v1/session/password` (existing, REQ-034). No new route (ADR-110).

## REST additions (0.4.0)

| Route | Who | Result |
|---|---|---|
| `GET /api/v1/teams`, `GET /api/v1/teams/{team}` | anyone | teams and their services |
| `GET /api/v1/endpoints` | anyone | endpoint rows with filters, at most 1000 |
| `PUT /api/v1/services/{service}/registration` | team token | 201, 204, 403, 409, 422 (see [teams](architecture-teams.md)) |
| `POST /api/v1/admin/users` | session, admin, CSRF | 201 with the account; temporary password |
| `PUT /api/v1/admin/settings/running`, `PUT /api/v1/admin/settings/startup` | session, admin, CSRF | 204; saved to the settings file, applied at next start |
| `PUT`, `DELETE /api/v1/admin/teams/{team}/services/{service}` | removed | 0.3.0 grant routes, gone (ADR-102) |
| `DELETE /api/v1/admin/teams/{team}` | writer or admin, CSRF | 204; the team's services are deleted (REQ-081, ADR-113) |
| `PUT /api/v1/admin/services/{service}/team` | admin, CSRF | 204; assigns the service to the team named in the body (REQ-082, ADR-114) |

Errors: from 0.6.1 a plain connection from another machine is closed at once (see [listeners](architecture-listeners.md)); the `403 https_required` answer of 0.4.0 is no longer sent.

## Non-functional targets (0.4.0, assumptions, not measured)

- Map page: renders 500 services with their lines in under 1 s in a current browser; filtering is client-side and instant.
- API endpoint query: under 300 ms for 10 000 endpoint rows on the reference database (assumption).
- The configuration sections load in one request each.

## Interface redesign (1.1.0)

Business rules: [interface](business-ui.md) (REQ-078, REQ-171), [service page](business-ui.md) (REQ-168), [faults](business-map.md) (REQ-169, REQ-170), [reference](business-map.md) (REQ-167). Decisions ADR-202 to ADR-211 in the private notes; the batches are in the plan.

**Layout.** One top menu: Teams (dropdown of team names, kept), Map, API, History, Configuration, then the signed-in user name. The entry of the open page is marked (`aria-current`). An entry with several areas shows them in a side menu on the left (220 px); below 720 px the side menu becomes a horizontal strip above the content. The heading of a page is the name of its area; no heading repeats the menu name.

| Entry | Routes and areas (side menu) |
|---|---|
| Teams | `/teams` (all teams, the side menu lists them), `/teams/{team}` (services of the team) |
| Map | `/map`: one area; the side panel of a service holds its fault controls (REQ-169) |
| API | `/api`: endpoints table with filters; each row links to `/api/reference?service=&version=` (the Swagger-style reference) and the full document (REQ-076) |
| History | `/history/outages`, `/history/broken` (one area per kind, REQ-069, REQ-070); `/history` redirects to the first |
| Configuration | `/config` redirects to the first area the role allows; `/config/teams`, `/config/users`, `/config/running`, `/config/database`, `/config/startup`, `/config/certificates`; a forbidden area answers 403 |
| Service | `/services/{service}`, not in the menu, reached from the map, the API and the team page |

**Service page** (REQ-168), in this order: a header with the name, team, alias, latest version and the graphic status (a faulty badge with its icon and severity text; red and yellow notification counts); four link tiles with icons (map filtered to the service, API filtered to it, outage and broken-contract history, team); the **fault area** (state, severity dropdown WARNING, HIGH, CRITICAL defaulted to HIGH, description with a 500-character counter, "Mark as faulty" and "Clear fault"; readers see the state only); the **verification area** (one row per check: icon, text status `passed`, `failed` or `warning`, check, consumer, provider, call, counterpart version, message); then versions, deployments, who calls it and what it calls, with every service name a link.

**Map** (REQ-170): a faulty node carries a severity badge with text; the side panel shows the description in full and the same fault fields as the service page.

**OpenAPI reference** (REQ-167, ADR-203, ADR-211): own rendering in `static/reference.js`, not a viewer library. Operations grouped by tag, each one a collapsible row with its method (as text on a coloured badge), path and summary; expanded: parameters table, request body and responses with their schema trees (local `$ref` followed, depth 8, cycles named). Plain text only; no request leaves the broker.

**Look** (ADR-207): light and dark from the system setting (`prefers-color-scheme`), no toggle; icons are an inline SVG sprite in the base page, always with a text label; contrast at least 4.5:1; keyboard reachable controls with a visible focus ring; usable from 320 px width; tables scroll sideways inside their box.

**Scripts** (ADR-206): `static/app.js` holds the shared helpers; `config.js`, `map.js`, `service.js` and `reference.js` load only on their pages. The Content Security Policy is unchanged: `script-src 'self'`, `style-src 'self'`, no inline script or style.

**Non-functional targets (1.1.0, assumptions):** the reference page renders 300 operations and 500 schemas in under 1 s; the added static assets are at most 120 KB of source; no page makes a request outside the broker.
