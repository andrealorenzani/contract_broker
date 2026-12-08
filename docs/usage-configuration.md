# Usage: sign-in, teams and configuration

The steps after the broker is running: sign in, change the first password, create a team and issue its token. The accounts, roles, configuration page and commands follow.

## First steps

1. Open `https://127.0.0.1:8080/login` (the broker serves HTTPS only, see [broker](usage-broker.md); the browser warns once about the local certificate, accept it) and sign in as `admin` with the password `password`. At the first sign-in the broker asks for a new password before anything else; it must have at least 12 characters.
2. Create a team and issue its write token, either on the configuration page `/config` (teams section, for `writer` and `admin`), or on the command line with the database address exported (see [database](usage-database.md)):

   ```sh
   ./target/release/contract_broker admin team add demo
   ./target/release/contract_broker admin token issue demo
   ```

   The token is printed once. Keep it: it writes the services of the team.
3. Give the token to the plugin through the environment, never in a POM: `export CONTRACTBROKER_TOKEN=<the token>` (see [plugin](usage-plugin.md)).

## Accounts and roles

- After 5 failed sign-ins for one account within 10 minutes, the broker refuses sign-ins for that account for 15 minutes. The refusal looks like a wrong password, and it can lock out an administrator too.

Anyone who can reach the broker can register an account through the API (`POST /api/v1/accounts`), at most 10 attempts per client address per hour, then a "too many requests" answer; a taken name still answers 409. A new account has the role `untrusted` and sees nothing until an administrator assigns another role.

| Role | Rights |
|---|---|
| `untrusted` | its own account and password only |
| `reader` | views the broker data on the web pages |
| `writer` | also adds and removes teams and manages write tokens |
| `admin` | also manages users and roles, resets passwords, views the settings, and moves a service to another team |

- Passwords have at least 12 characters, at most 1024 bytes, differ from the username, and differ from the current password when changed. There are no other composition rules.
- Sessions end after 30 minutes unused or 12 hours after sign-in. Changing a password ends the other sessions of the account; disabling an account ends all its sessions.
- The broker never removes the last enabled administrator, and the command line applies the same rule, so an operator with access to the host can always recover an administrator.

### The first administrator

When the database has no administrator, the broker creates the account `admin` with the password `password` at start-up. The password is written in this documentation, so anyone can use it until it is changed. **Sign in and change it before the broker is reachable by anyone else**: whoever reaches the broker first can sign in as `admin` and take it. At the first sign-in the broker requires the change before anything else.

## Configuration page

- `/login`: sign-in.
- `/config`: the Configuration entry, with a side menu of seven areas, each at its own address: `/config/teams` (teams and write tokens, for `writer` and `admin`), `/config/users` (users, roles and passwords, for `admin`), `/config/running` (running settings), `/config/database`, `/config/startup` (start-up settings) and `/config/certificates` and `/config/retention` (the settings areas, for `admin`). The account panel is shown to every role. A signed-out visit to `/config` goes to the sign-in page.
- `/` and the service pages: the data pages, for `reader` and higher.
- Retention (`/config/retention`, administrator; off after the upgrade and by default): a switch that turns deletion on, and its limits. Verification runs older than `runMonths` (6 by default, 1 to 120) or beyond the newest `runLimit` (200 by default, 1 to 10000) are deleted, per consumer and service, with their broken-contract evidence; audit history older than `historyMonths` (6 by default) is deleted too. The change takes effect at once. A consumer whose runs all age out has no test result until its next run.
- A team has one active write token. The page replaces it in one step and shows the new token once.
- A database setting takes effect at once, after a connection test. The other settings (listen address, certificate and key, loopback plain HTTP port, body limit, pool size, request timeout) take effect at the next start. The page never shows the database password or a token.

## Teams and tokens

A team has one active write token. To replace it on the command line, revoke it and issue a new one; the old token gets 401 at once. The token is never written in a POM: the plugin reads it from `CONTRACTBROKER_TOKEN` or `-Dcontractbroker.token`.

**Ownership.** A service has one owner team. Its first `verify` or `publish` registers it to the team of the token (`PUT /api/v1/services/{service}/registration`); after that only that team's token writes it, and a token of another team is refused. Removing a team revokes its token at once, deletes its services with their data and keeps its name reserved. An administrator moves a service to another team on the configuration page or with `admin service assign`. A writer cannot yet move or delete a single service (see the roadmap). Ownership set by the upgrade is described in [upgrading to 0.4.0](usage-upgrade.md#upgrading-to-040).

## Running the commands

The administration commands act on the same data as the configuration page and need the database URL.

```sh
contract_broker admin team add payments-team
contract_broker admin service assign billing payments-team   # administrator: moves the service to the team
contract_broker admin team remove payments-team      # deletes its services and data; the name stays reserved
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin fault list                     # faulty services, severity and description
contract_broker admin fault set billing --severity HIGH --description "timeouts"
contract_broker admin fault clear billing
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin user list
printf '%s\n' "$TEMPORARY" | contract_broker admin user add ada reader
contract_broker admin user role ada admin
contract_broker admin user disable ada               # or: enable
printf '%s\n' "$TEMPORARY" | contract_broker admin user set-password ada
```

`user add` and `set-password` read the first line of standard input and set a temporary password, which the user must change at the next sign-in. The typed input is not hidden.

## Using the API from scripts

Reads of the REST API need no account. Writes need one of two credentials:

- A team write token, sent as `Authorization: Bearer <token>`, for a service the team owns (the plugin registers it first).
- A session of an account with the right, from a sign-in. Every write sends the session cookie, `Content-Type: application/json` and the `X-CSRF-Token` returned at sign-in. Sign-in and registration send `Content-Type: application/json` too.

```sh
curl -c jar -H 'Content-Type: application/json' https://broker.example.com:8443/api/v1/session \
  -d '{"username":"ada","password":"..."}'          # answers with "csrf_token"
curl -b jar -H 'Content-Type: application/json' -H "X-CSRF-Token: $TOKEN" \
  -X POST https://broker.example.com:8443/api/v1/admin/teams/payments-team/token
```

