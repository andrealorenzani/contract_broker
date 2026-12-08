# Business: configuration page

Every setting the broker needs while it runs is changed in one place: a simple HTML page served by the broker itself, with the menu Configuration. The page calls the broker's REST API, so no client has to be installed. A user sees the parts of the page that the role allows (see [accounts and roles](business-access.md)).

## What it configures

Six areas, opened from a side menu of the Configuration entry (1.1.0, REQ-078; before that, five sections full width in 0.4.0):

- **Teams**: create teams; issue a write token for a team (shown once), revoke it, replace it. Remove a team: its services go with it (REQ-081). An administrator assigns a service to another team (REQ-082). Services are not granted here: a team's services are the ones its token registers (REQ-072).
- **Users**: create an account with a role and a temporary password, change roles, disable, reset passwords (administrator).
- **Running settings**: body limit, connection pool size and request timeout (administrator).- **Database**: the engine and its connection, tested before it is saved (administrator).
- **Start-up settings**: listen addresses, certificate and key, and the loopback plain HTTP port (administrator; the remote plain HTTP address is removed at 0.6.1, REQ-147). They are changed in the page and take effect at the next start.
- **Certificates** (1.1.0): the certificate and key in use, and the reload of the certificate (REQ-091; administrator).

The page does not edit contract definitions: those come from the Maven plugin and from pipelines (see [broker](business-broker.md)).

## Menu and layout (0.4.0)

- The menu order is Teams, Map, API, Configuration. The History menu is kept (accepted departure from the 0.4.0 plan). The name of the page's configuration menu was `Account and Configuration` until 0.3.0.
- The user name on the right of the menu opens the account page (REQ-079).

## Requirements

- REQ-039 (implemented): Every runtime configuration of the broker is set on the configuration page, in the sections of REQ-078: teams and write tokens (REQ-030), users and roles, running settings, database and start-up settings. The page is plain HTML served by the broker, usable from a current browser with no installation.
- REQ-040 (implemented): The page shows only what the signed-in role allows, and the broker refuses every action the role does not allow, whatever the page shows. Hiding a button is never the only protection.
- REQ-073 (implemented): The menu has a Teams entry, placed before Map, with a dropdown listing the team names. Clicking a team opens the team's page with its name and the services registered to it (REQ-072). The Teams entry is shown to readers, writers and administrators.
- REQ-078 (implemented): The Configuration entry of the top menu has a side menu with six areas: Teams, Users, Running settings, Database, Start-up settings and Certificates. Each area opens its own view of tables and forms (REQ-171); the page shows no heading `Configuration` above them. Each area is shown only when the role allows it (REQ-040). Accepted when a test of each area's view finds only that area's content and no `Configuration` heading.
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
