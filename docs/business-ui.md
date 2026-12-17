# Business: configuration page

Every setting the broker needs while it runs is changed in one place: a simple HTML page served by the broker itself, with the menu Configuration. The page calls the broker's REST API, so no client has to be installed. A user sees the parts of the page that the role allows (see [accounts and roles](business-access.md)).

## What it configures

Seven areas, opened from a side menu of the Configuration entry (1.1.0, REQ-078; Retention added at 1.2.0; before 1.1.0, five sections full width in 0.4.0):

- **Teams**: create teams; issue a write token for a team (shown once), revoke it, replace it. Remove a team: its services go with it (REQ-081). An administrator assigns a service to another team (REQ-082). Services are not granted here: a team's services are the ones its token registers (REQ-072).
- **Users**: create an account with a role and a temporary password, change roles, disable, reset passwords (administrator).
- **Running settings**: body limit, connection pool size and request timeout (administrator).
- **Database**: the engine and its connection, tested before it is saved (administrator).
- **Start-up settings**: listen addresses, certificate and key, and the loopback plain HTTP port (administrator; the remote plain HTTP address is removed at 0.6.1, REQ-147). They are changed in the page and take effect at the next start.
- **Certificates** (1.1.0): the certificate and key in use, and the reload of the certificate (REQ-091; administrator).
- **Retention** (1.2.0): the switch that turns retention on and off, and its limits for verification runs and audit history (REQ-189, REQ-190; administrator). Off after the upgrade and by default.

The page does not edit contract definitions: those come from the Maven plugin and from pipelines (see [broker](business-broker.md)).

## Menu and layout (0.4.0)

- The menu order is Teams, Map, API, Configuration. The History menu is kept (accepted departure from the 0.4.0 plan). The name of the page's configuration menu was `Account and Configuration` until 0.3.0.
- The user name on the right of the menu opens the account page (REQ-079).

## Requirements

- REQ-039 (implemented): Every runtime configuration of the broker is set on the configuration page, in the sections of REQ-078: teams and write tokens (REQ-030), users and roles, running settings, database and start-up settings. The page is plain HTML served by the broker, usable from a current browser with no installation.
- REQ-040 (implemented): The page shows only what the signed-in role allows, and the broker refuses every action the role does not allow, whatever the page shows. Hiding a button is never the only protection.
- REQ-073 (implemented): The menu has a Teams entry, placed before Map, with a dropdown listing the team names. Clicking a team opens the team tree (REQ-215) at that team, expanded in place; the address `/teams/{team}` redirects to the tree at that team. The Teams entry is shown to readers, writers and administrators.
- REQ-078 (implemented): The Configuration entry of the top menu has a side menu with seven areas: Teams, Users, Running settings, Database, Start-up settings, Certificates and Retention. Each area opens its own view of tables and forms (REQ-171); the page shows no heading `Configuration` above them. Each area is shown only when the role allows it (REQ-040). Accepted when a test of each area's view finds only that area's content and no `Configuration` heading.
- REQ-079 (implemented): The user name shown on the right of the menu opens the account page with the user name, the role and the change-password form (REQ-034). Every signed-in account can open it.

## Decisions

- The command-line admin commands (`contract_broker admin ...`) stay. Operators can administer without the page, and both act on the same data.
- Start-up settings (listen addresses, certificate and key, loopback plain HTTP port) and the running settings (body limit, pool size, request timeout) are changed in the page. The page says when a change takes effect; from 0.2.0 they take effect at the next start (REQ-051). The database settings take effect at once after the connection test.
- The first start is handled by the initial administrator account (REQ-038); the page cannot be used for anything else until its password is changed.

## Out of scope for 0.1.0

- Editing contract definitions on the page.
- An audit log of configuration changes, single sign-on, confirmation of registration by e-mail, two-factor sign-in.

## Known limitations (expected)

- Changes made on the page take effect at once for the database; there is no review step before a token is revoked or a role is removed.
- Start-up settings take effect at the next start (REQ-051), so a change made on the page is not live until then.

## Requirements (1.1.0)

- REQ-168 (implemented): The service page opens from the map's side panel, from the API page and from the team page. It shows, in this order: a header with the service name, team, alias, latest version and a graphic status (a faulty badge with its severity, and the red or yellow notification counts); link tiles to the map filtered to the service, to the API page filtered to it, to its outage and broken-contract history, and to its team; the fault controls of REQ-169 as their own area; the verification results as their own area, one row per check with an icon and a text status (passed, failed, warning). Only a failed verification check is called a broken contract. Accepted when a test of the page data finds the four links, and every verification row carries an icon and a text status, so no status is shown by colour alone.
- REQ-171 (implemented): Every entry of the top menu (Teams, Map, API, History, Configuration) opens its own page. An entry with several areas lists them in a side menu, each reachable by its own link, and each area is a table, a form or a graphic, not a text block under a heading that repeats the menu name. The History entry has one area per kind of history the broker keeps (REQ-069, REQ-070). Accepted when each entry's page lists its areas in the side menu and each area's link opens only that area.

## Decisions (1.1.0)

- "Dialog" in the request means the view that a menu entry opens (MINOR); no modal window is required.
- "Service definition" means the service page of REQ-168, reached from the map, the API page and the team page (MINOR).
- The fault controls and the verification area are on the service page; the map's side panel keeps its controls (REQ-056), now with the fields of REQ-169 (MINOR).
- The Configuration areas keep the rules of REQ-039 and REQ-040; the Certificates area holds the certificate and key in use and the reload of REQ-091 (MINOR).

## Requirements (1.2.0)

- REQ-182 (implemented): The service page shows a test badge next to the faulty badge, from the verification checks of REQ-026. It takes each consumer's latest verification run against the service, in any environment; a consumer with no run left (REQ-189) does not count. Red `All consumers broken` when every such consumer has at least one failing check in its latest run; this wins over yellow. Yellow `Not all tests pass` when at least one check fails in any of them. Green `All tests pass` when the service has at least one such consumer and neither red nor yellow holds; grey `No test results` when no consumer has a run left. Accepted when a test of the page data gives each of the four states, a consumer's latest run in another environment is the one counted, a consumer whose run was removed does not count, and red wins when both red and yellow hold.
- REQ-183 (implemented): The service page has a `Report as faulty` section, collapsed by default. Expanded, it shows the severity (values and default of REQ-169), the reason (the description of REQ-169) and a red button that marks the service faulty (REQ-056). The map's side panel keeps its own controls. Accepted when a test of the page data finds the three controls in the section and the button marks the service faulty with the chosen severity and reason.
- REQ-184 (implemented): The service page has an expandable verification results section that lists the last five verification runs of the service, whatever their outcome, newest first, one row per run, with an icon and a text status (passed, failed, warning; REQ-168). Every one of the five rows can be expanded to see the details of that run, if any (its findings). Accepted when a test with seven runs finds five rows, the five newest, each with its icon and text status, and each row expands to its findings (none for a run with no findings).
- REQ-185 (implemented): Below the verification results, in the lower right, a `See all` button. It is active when the service has more than five verification runs and grey (disabled) otherwise. Active, it opens a page with all the service's verification runs, 100 runs per page. Accepted when a test with six runs finds an active button, with five a grey one, and 101 runs give two pages.
- REQ-186 (implemented): The service page has an expandable section that holds, in this order: the latest version, the deployments per environment (REQ-003), the services that call the service and the services it calls. Accepted when a test of the page data finds the four parts in that order in one section.
- REQ-192 (implemented): The user list and the team list on the configuration page show 100 entries per page, with the total number and previous and next links. Accepted when a test with 101 users gives two pages, the second with one user, and the same holds for teams.

## Decisions (1.2.0)

- The owner chose the badge scope (REQ-182: each consumer's latest run, any environment) and the results section (REQ-184: the last five runs whatever their outcome, so passed runs are not grouped; each row expands to its details, owner's correction).
- "Report as faulty" collapses by default; when the service is already faulty it shows the current severity and reason (MINOR).
- The `See all` page pages only the verification runs, at 100 per page (REQ-185). The user and team lists are paged at 100 (REQ-192); the REST API lists are paged only on request (REQ-191), so existing API clients see no change (MINOR).

## Changed at PLAN 2.1.0

- The team page of REQ-073 is replaced by the expandable tree of teams, microservices, APIs and endpoints (REQ-215). The service page of REQ-168 is reached from the tree. See [navigation](business-navigation.md).
