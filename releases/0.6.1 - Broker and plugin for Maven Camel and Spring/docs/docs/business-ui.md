# Business: configuration page

Every setting the broker needs while it runs is changed in one place: a simple HTML page served by the broker itself, with the menu Configuration. The page calls the broker's REST API, so no client has to be installed. A user sees the parts of the page that the role allows (see [accounts and roles](business-access.md)).

## What it configures

Five sections, each full width on the page (0.4.0, REQ-078):

- **Teams**: create teams; issue a write token for a team (shown once), revoke it, replace it. Remove a team: its services go with it (REQ-081). An administrator assigns a service to another team (REQ-082). Services are not granted here: a team's services are the ones its token registers (REQ-072).
- **Users**: create an account with a role and a temporary password, change roles, disable, reset passwords (administrator).
- **Running settings**: body limit, connection pool size and request timeout (administrator).- **Database**: the engine and its connection, tested before it is saved (administrator).
- **Start-up settings**: listen addresses, certificate and key, and the loopback plain HTTP port (administrator; the remote plain HTTP address is removed at 0.6.1, REQ-147). They are changed in the page and take effect at the next start.

The page does not edit contract definitions: those come from the Maven plugin and from pipelines (see [broker](business-broker.md)).

## Menu and layout (0.4.0)

- The menu order is Teams, Map, API, Configuration. The History menu is kept (accepted departure from the 0.4.0 plan). The name of the page's configuration menu was `Account and Configuration` until 0.3.0.
- The user name on the right of the menu opens the account page (REQ-079).

## Requirements

- REQ-039 (implemented): Every runtime configuration of the broker is set on the configuration page, in the sections of REQ-078: teams and write tokens (REQ-030), users and roles, running settings, database and start-up settings. The page is plain HTML served by the broker, usable from a current browser with no installation.
- REQ-040 (implemented): The page shows only what the signed-in role allows, and the broker refuses every action the role does not allow, whatever the page shows. Hiding a button is never the only protection.
- REQ-073 (implemented): The menu has a Teams entry, placed before Map, with a dropdown listing the team names. Clicking a team opens the team's page with its name and the services registered to it (REQ-072). The Teams entry is shown to readers, writers and administrators.
- REQ-078 (implemented): The former `Account and Configuration` menu is `Configuration`, with the five sections above, laid out to cover the full width of the page, each section a clear panel. Each section is shown only when the role allows it (REQ-040).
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
