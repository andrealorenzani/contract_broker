# Business: configuration page

Every setting the broker needs while it runs is changed in one place: a simple HTML page served by the broker itself. The page calls the broker's REST API, so no client has to be installed. A user sees the parts of the page that the role allows (see [accounts and roles](business-access.md)).

## What it configures

- **Users and roles**: register, promote, disable, reset passwords (administrator).
- **Teams**: create and remove teams.
- **Write tokens**: issue a token for a team (shown once), revoke it, replace it.
- **Service grants**: the services each team may write for.
- **Start-up settings**: shown read-only, without secrets. They are changed in the environment and need a restart (see decisions).

The page does not edit contract definitions: those come from the Maven plugin and from pipelines (see [broker](business-broker.md)).

## Requirements

- REQ-039 (implemented): Every runtime configuration of the broker is set on the configuration page: users and roles, teams, write tokens and service grants (REQ-030, REQ-031). The page is plain HTML served by the broker, usable from a current browser with no installation.
- REQ-040 (implemented): The page shows only what the signed-in role allows, and the broker refuses every action the role does not allow, whatever the page shows. Hiding a button is never the only protection.

## Decisions

- The command-line admin commands (`contract_broker admin ...`) stay. Operators can administer without the page, and both act on the same data.
- Start-up settings (database address, listen address, body limit, pool size, request timeout) stay environment variables: changing them needs a restart, so the page only shows them. From 0.2.0 the interface may change them and they take effect at the next start (REQ-051, which supersedes the read-only part of REQ-039).
- The first start is handled by the initial administrator account (REQ-038); the page cannot be used for anything else until its password is changed.

## Out of scope for 0.1.0

- Editing contract definitions on the page.
- An audit log of configuration changes, single sign-on, confirmation of registration by e-mail, two-factor sign-in.

## Known limitations (expected)

- Changes made on the page take effect at once; there is no review step before a token is revoked or a role is removed.
