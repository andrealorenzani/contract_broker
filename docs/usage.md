# Usage details

Details of the usage, the known limitations and the latest changes. The short introduction is in the [README](../README.md#usage).

## Running the broker

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database
export CONTRACTBROKER_LISTEN=0.0.0.0:8443
export CONTRACTBROKER_TLS_CERT=/etc/contract-broker/tls.crt
export CONTRACTBROKER_TLS_KEY=/etc/contract-broker/tls.key
contract_broker serve
```

The database tables are created or updated at start-up. `GET /health` answers 200 when the broker can read its store within 5 seconds and 503 when it cannot; it needs no sign-in and gives no details. `contract_broker health` asks it from this machine. The other options are listed in [code](code-broker.md#running).

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--database-allow-unencrypted` | `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED` | `false`; `true` accepts a database address of another machine without TLS, see [database engines](#database-engines) |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080`; an IP address and a port, host names are refused |
| `--http-listen` | `CONTRACTBROKER_HTTP_LISTEN` | none; a further plain HTTP address next to the HTTPS main listener, for team token calls and reads from other machines (see [plain HTTP](#plain-http)) |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | none; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | none; PEM private key, not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## Starting with a double click

Running the executable with no arguments starts the launcher: the broker serves HTTPS on `127.0.0.1:8080` with a certificate generated on the machine, keeps the certificate and key in the `tls` folder next to the settings file, and opens the user interface in the default browser. The printed address carries a launch token that the set-up page sends in the `X-Setup-Token` header. The browser shows a certificate warning that the user accepts for this address only. On Windows a console window shows the output; on macOS a Terminal window does. macOS may require allowing the unsigned executable (not verified).

With no database configured, the set-up page asks for the host, port, database name, user and password, tests the connection and saves the settings to a local settings file. The database password is never shown again. A setting given by an environment variable overrides the file. The broker can also run with no database: it shows a warning, and every REST API and MCP call returns an error saying that no database is connected.

## HTTPS and certificates

- With a certificate and a key the broker serves HTTPS only, on the address it is given. Without them it serves plain HTTP on the address it is given, which may be any address; see [plain HTTP](#plain-http).
- Giving only one of the certificate and the key refuses the start-up.
- The key file must not be readable by its group or by others on Unix; otherwise the broker refuses to start (`chmod 0400`, owned by the broker's user). Docker Desktop bind mounts may show other owners or modes, so this check may refuse a valid key: fix the owner and mode of the file.
- Only TLS 1.3 is accepted. Clients that cannot speak TLS 1.3 cannot connect. Client certificates are not used.
- The certificate and key are read at start-up. To renew them, replace the files and restart the broker, or reload them without a restart from the configuration page (an administrator action; there is no command-line reload yet). A failed reload keeps the current certificate. There is no automatic watch of the files and no automatic issuance.
- At start-up the broker writes a warning when the certificate expires within 30 days, and an error when it has expired; it still starts.
- A connection has 10 seconds to finish its TLS handshake, and a client has 30 seconds to send the request headers (also while an idle kept connection waits for its next request). At most 1024 connections are open at once.
- Every HTTPS response carries `Strict-Transport-Security: max-age=31536000`: a browser that has seen it keeps using HTTPS for that site for a year after the last HTTPS response.
- The Maven plugin uses the JDK trust store. For a server signed by an internal certificate authority, set the plugin option `caCertificate` (or the environment variable `CONTRACTBROKER_CA_CERTIFICATE`) to the PEM or DER file of that authority; the file is trusted besides the JDK authorities, and without it only those are trusted.

## Plain HTTP

- Without a certificate and key, the broker serves plain HTTP on its address, from any machine. A `--http-listen` address (`CONTRACTBROKER_HTTP_LISTEN`) adds a plain listener next to an HTTPS main listener, so that team token calls work over HTTP too. It must differ from the main address.
- Team write tokens and reads travel in clear: a team token sent over plain HTTP can be read on the network. The broker writes one warning line for each plain listener that accepts other machines.
- Host names: plain HTTP and the launcher accept only the listener address by default. Behind a reverse proxy that keeps the public Host name, an administrator lists that name in the accepted host names on the configuration page, which applies at once; any other Host name gets `403 forbidden_host`.
- A connection from the local machine gets every route. A connection from another machine gets only the team write tokens for services and the registration route, the REST reads (services, teams, endpoints, map, faults, history, status) and the MCP endpoint. Sign-in, passwords, accounts, the configuration page, the set-up and the session cookie are never served to it, so they never cross the network in clear.
- The double-click launcher stays HTTPS on loopback and has no plain listener.
- The container serves plain HTTP only when its two TLS variables are set empty (see [container](#container)).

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
- `/config`: the account panel for every role; teams, services and write tokens for `writer` and `admin`; users, roles and passwords, and the read-only settings for `admin`.
- `/` and the service pages: the data pages, for `reader` and higher.
- A team has one active write token. The page replaces it in one step and shows the new token once.
- The settings (listen address, transport mode, certificate path, body limit, pool size, request timeout, database host and name) are shown but not changed on the page: change the environment and restart the broker. The page never shows the database password or a token.

## Container

The image `ghcr.io/andrealorenzani/contract_broker` (once published) runs `contract_broker serve` on port 8443 with HTTPS. Build it locally with `docker build -t contract_broker .`.

The image declares a health check that runs `contract_broker health`, so the container engine marks a stuck broker as unhealthy. A certificate renewed on disk but not yet reloaded makes that check fail.

- The image holds no certificate, no key, no database address and no token. Mount a directory holding `tls.crt` and `tls.key` at `/run/contract-broker/tls`, read-only.
- The key must be readable by UID 65532 (the non-root user of the image) and by no other account, for example `chown 65532 tls.key` and `chmod 0400 tls.key` on the host.
- Without the mounted files the container stops at start-up and names the missing file.
- With the two TLS variables set empty, the container serves plain HTTP instead and never generates a certificate (0.4.0; see [plain HTTP](#plain-http)).
- The image is built for `linux/amd64` only. Its base images are pinned by digest: a new base is taken only when the digest is changed on purpose.
- Renewal: replace the two files and restart the container.
- A release publishes the image with the version and `latest` tags. A new package may be private by default: its owner sets it public once in the package settings.

## Running the commands

The administration commands act on the same data as the configuration page and need the database URL.

```sh
contract_broker admin team add payments-team
contract_broker admin service assign billing payments-team   # administrator: moves the service to the team
contract_broker admin team remove payments-team      # deletes its services and data; the name stays reserved
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin user list
printf '%s\n' "$TEMPORARY" | contract_broker admin user add ada reader
contract_broker admin user role ada admin
contract_broker admin user disable ada               # or: enable
printf '%s\n' "$TEMPORARY" | contract_broker admin user set-password ada
```

`user add` and `set-password` read the first line of standard input and set a temporary password, which the user must change at the next sign-in. The typed input is not hidden.

## Teams and tokens

A team has one active write token. To replace it on the command line, revoke it and issue a new one; the old token gets 401 at once. The token is never written in a POM: the plugin reads it from `CONTRACTBROKER_TOKEN` or `-Dcontractbroker.token`.

**Ownership.** A service has one owner team. Its first `verify` or `publish` registers it to the team of the token (`PUT /api/v1/services/{service}/registration`); after that only that team's token writes it, and a token of another team is refused. Removing a team revokes its token at once, deletes its services with their data and keeps its name reserved. An administrator moves a service to another team on the configuration page or with `admin service assign`. A writer cannot yet move or delete a single service (see the roadmap). Ownership set by the upgrade is described in [upgrading to 0.4.0](#upgrading-to-040).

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

## Maven plugin

Add `contract-annotations` and `contract-maven-plugin` (group `name.andrealorenzani.contractbroker`, version `0.4.0`, installed locally as described in the [README](../README.md#installation)) to a Spring Boot 3.x or later project, and set `brokerUrl` and `environment` in the plugin configuration. The goal `verify` (test phase) checks the project's contracts against the broker in both directions; `publish` (package phase) sends them, from the main branch by default. Builds fail on broken contracts by default; each check can be set to `fail`, `warn` or `ignore`. The plugin warns in the build log about `http://` to a broker that is not on loopback, because the token travels without encryption; the property `contractbroker.allowInsecureHttp` is ignored since 0.4.0. `verify` and `publish` first register the service to the team of the token. All settings are listed in [plugin settings](code-plugin.md#using-the-plugin).

## Service aliases

`@ContractServiceName("name")` on the Spring Boot application class gives the service an alias, published with the service. An alias is unique in the broker: a second service that claims it is refused when it publishes. `@ContractProvider` accepts a service name or an alias; a name that matches nothing fails the build as before.

## Interaction map and faults

The broker page draws one node per service and a line between two services when the first calls the second; the part near the caller is yellow and the part near the callee is green. A writer or an administrator sets a service faulty or clears it on the map; the faulty state, who set it and when survive a restart. While a fault lasts, the direct callers of the service show a red notification and its direct dependencies show a yellow one. The REST API lists the map, the faults and the notifications, and sets or clears a fault with a write token that covers the service; reads stay open. The MCP endpoint offers the same operations with the same token rules.

## Naming the target of a call

Mark the provider with `@ContractProvider("name")`, on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.

## External providers

A provider that is not a service of the broker can be given a Swagger file with `externalSwaggers` (for example `<payments>src/contracts/payments.yaml</payments>`). A file declared in the POM takes precedence over the file held by the broker, and a declared file that cannot be used fails the calls.

## Path parameters

Path parameters are compared by position, not by name: `/users/{id}` and `/users/{userId}` describe the same path.

## Database engines

The operator chooses the database on the set-up screen, or with the database address (`CONTRACTBROKER_DATABASE_URL`) for the forms below. Data survives a restart on every engine except memory.

| Engine | Address | Settings |
|---|---|---|
| PostgreSQL | `postgres://` or `postgresql://` | host, port (5432), database, user, password |
| MySQL | `mysql://` | host, port (3306), database, user, password |
| SQLite | `sqlite:` and the file path | file path; the folder must exist, the file is created if missing |
| Redis | `redis://` or `rediss://` | host, port (6379), key namespace, optional user and password |
| Cassandra | set-up screen or `config database set` | contact points (`host:port`), keyspace, replication factor (default one, for development), optional user and password |
| DynamoDB | set-up screen or `config database set` | region, optional endpoint URL (for DynamoDB Local), table prefix; credentials only from the AWS default chain (environment, shared profile, or instance or task role) |
| Memory | set-up screen or `config database set` | none; nothing survives a restart; accepted only when the broker listens on a loopback address |

On the command line, `config database set` takes the same settings as options: `--engine`, `--host`, `--port`, `--name`, `--user`, `--file`, `--contact-points`, `--replication-factor`, `--data-center`, `--region`, `--endpoint` and `--allow-unencrypted`.

A database is created when it does not exist (PostgreSQL, MySQL, Cassandra and Redis; SQLite creates the file; DynamoDB creates the missing tables). The account must have the right to create it: otherwise the broker refuses the settings, names the missing right (for example `CREATEDB` in PostgreSQL), and saves nothing. An existing database is used as it is. Database names use letters, digits and underscore, start with a letter, and have at most 48 characters. Changing the engine or the database does not move existing data. Redis cluster is not supported.

### Database on another machine

A database address that reaches another machine must use TLS: a PostgreSQL address such as `postgres://user:password@host/database` needs TLS on the server when the host is not a loopback address. To use a database on another machine without TLS, opt out explicitly: start the broker with `--database-allow-unencrypted` or `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, or, for settings entered field by field, use the matching option of the set-up screen or `--allow-unencrypted` with `config database set`. The data then crosses the network unencrypted, and the operator takes that risk.

Upgrading from 0.2.0:

- An existing `CONTRACTBROKER_DATABASE_URL` that points to a PostgreSQL server on another machine without TLS needs `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, or TLS on the server, to keep working.
- A settings file written by 0.2.0 that points to a remote PostgreSQL without TLS needs `allow_unencrypted` set to `true`.

Cassandra nodes must advertise an address that the broker can reach: set `broadcast_rpc_address` in the configuration of each node to that address.

## Outages and history

A service that goes down declares it with its team write token: `POST /api/v1/services/{service}/outage`, with an empty body or `{}`. The route is in the REST API only; the MCP endpoint does not declare outages in 0.3.0. The broker marks the service faulty on the map and answers with the affected components, each with a severity:

- the services that call the down service get the severity of their calls to it: `WARNING`, `HIGH` or `CRITICAL`;
- the services that the down service calls always get `WARNING`.

A provider sets the severity of its calls in the plugin with `@ContractProvider("name", severity = CRITICAL)`; the default is `HIGH`. A caller with several calls to the same provider gets the highest severity. A client definition published before 0.3.0 counts as `HIGH`. The fault stays until someone clears it with `DELETE /api/v1/services/{service}/fault`. A team declares the outage of its own services only, so a consumer cannot report a provider down with its own token.

The audit history keeps every outage declaration, every fault set or cleared (on the map, by the API, by MCP or from the command line) and every failed verification run. It survives a restart and entries are never changed or removed:

- `GET /api/v1/history/outages?service=<name>` (open read) lists outages and fault changes;
- `GET /api/v1/history/broken-contracts?service=<name>` (open read) lists the failed verification runs with their findings;
- the `/history` page shows both lists to signed-in readers.

Entries are newest first. `limit` defaults to 100 and is at most 500; `before` is the cursor of the last entry of the previous page.

## Upgrading to 0.4.1

- Sign-in and registration limits are on by default and have no setting. Registration counts attempts per client address, 10 per hour: a build that registers many new services at once from one address can reach the limit until the hour passes.
- Behind a reverse proxy that keeps the public Host name, list that name in the accepted host names on the configuration page (see [plain HTTP](#plain-http)).
- Cassandra: the database TLS rule now covers every node that the driver finds from a contact point. A cluster that does not speak TLS needs the opt-out `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, and the broker then writes a warning at start-up.
- At start-up the broker removes the documents and chunks of failed publications that no stored version refers to; no action is needed.
- Configuration changes are written to the history from this version; earlier changes are not recorded.
- Container: the base images are pinned by digest, and the image has a health check that the container engine reports.
- Certificate: the broker warns at start-up when the certificate expires within 30 days; a renewed certificate can be reloaded on the configuration page instead of restarting.
- Plugin: the optional `caCertificate` setting (see [Maven plugin](#maven-plugin)); the plugin libraries are relocated, with no change to its settings; Spring Boot 4 projects are read.
- `admin user set-password` reads the password without showing it; a piped password still works.
- Two broker instances that share one PostgreSQL database serve the same services; one instance needs no change.

## Upgrading to 0.4.0

- Service grants become ownership on the first start. On SQL databases each service goes to the team with the lowest id among the teams granted to it; on key-value databases (Redis, DynamoDB, Cassandra) to the team with the first name in byte order. A service with no grant stays unowned until a team registers it.
- The grant commands and routes are gone: `admin team grant`, `admin team revoke`, and `PUT` and `DELETE /api/v1/admin/teams/{team}/services/{service}`. A token is revoked with `admin token revoke`.
- A plugin of 0.3.0 cannot write a new or an unowned service: upgrade the plugin with the broker, so that its first `verify` or `publish` registers the service.
- Cassandra: on the first open the records of the earlier release move into one partition, `core`. Stop the older broker first; the move is not atomic and is safe to run again.
- DynamoDB: the database role needs `dynamodb:ConditionCheckItem`, besides the table rights.
- Without a certificate the broker now serves plain HTTP on any address: check the network before starting it that way (see [plain HTTP](#plain-http)).

## Known limitations

Database and outages:

- Redis cluster is not supported: one Redis server only.
- The operator runs and backs up each database server. The broker does not encrypt stored data: the SQLite file, the Redis and Cassandra servers and the DynamoDB tables are not encrypted by the broker.
- The memory store keeps nothing across a restart.
- The unencrypted opt-out sends the data unencrypted across the network; the broker writes a warning at start-up while it is set.
- The DynamoDB engine has not been tested against AWS, and TLS to MySQL, Redis and Cassandra is not tested yet. DynamoDB uses on-demand billing, so the cost of each request falls on the owner account.
- An outage marks only the direct neighbours of the service on the map and does not fail builds.
- The outage and broken-contract histories have no time limit and cannot be edited or deleted.
- Cassandra uses the operating system root certificates only, so a private certificate authority cannot secure its connections.


Transport and accounts:

- The certificate reload is on the configuration page only: there is no command-line reload, no automatic watch of the files and no automatic issuance.
- TLS 1.3 only; no client certificates; no OCSP stapling.
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response.
- Plain HTTP carries team tokens and reads without encryption from any address; Safari may refuse the session cookie on loopback plain HTTP.
- The key file check may refuse a valid key on Docker Desktop bind mounts.
- The initial password `password` is public until it is changed; whoever reaches the broker first can take the `admin` account.
- Passwords and session cookies are accepted only over HTTPS or from loopback; plain HTTP from another machine never carries them.
- Registration answers 409 for a taken name, so it reveals which names exist.
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows.
- The four roles are fixed; there is no custom role.
- Only a length rule for passwords; there is no breach check and no second factor.
- Sign-in locks an account for 15 minutes after 5 failed attempts within 10 minutes, which anyone can trigger for any account, administrators included; registration limits each client address, so clients behind one proxy or NAT share one limit.
- Accounts cannot be deleted, only disabled; the user and team lists are not paginated.
- Changes on the configuration page take effect at once, without review, and each one is recorded in the history (who, when, setting, old and new value; never a password or token); most settings need a restart.

Teams and ownership:

- A writer cannot move or delete a single service; an administrator moves a service with `admin service assign`, and a single service cannot be deleted yet.
- Removing a team deletes its services and their data, but keeps the broken-contract archive and the outage history; neither can be edited or deleted.
- Moves, removals and assignments are not written to a history: only the logs show who made them.
- Each service has one owner, so a second team cannot publish under the same service name.

Container:

- The container image is built for `linux/amd64` only.
- The first publication to the GitHub Container Registry is not yet verified; until the first release tag it is unproven.

Analysis:

- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not skipped.
- Constant values are followed to a depth of 3; deeper URL constructions are reported as unresolved.
- Strict defaults can block a build on an external provider until the provider is declared or a Swagger file is attached.
- An external provider with no file declared in the POM is validated only if the broker holds a file for that service and exact version.
- `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files.
- Only Spring Boot 3.x and 4.x projects are analysed, with Jackson 2 or Jackson 3 annotations; Spring Boot 2.x is not supported. Spring Boot 4 is checked on a fixture project only. Kotlin is not tested.
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes.
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content.
- A leaked team token can write for that team's services until an administrator revokes it.
- The last publish of a service and version replaces its definitions, so a version can change without a new version number.
- The broker has no pagination of the REST API and no retention of verification runs.

Start and database:

- The launch address with its token is visible in the process list to other local users while the set-up runs.
- The Host check of plain HTTP and of the launcher refuses a reverse proxy that keeps the public Host header (`403 forbidden_host`) unless its host name is accepted, see [plain HTTP](#plain-http).
- The database password is kept in clear in the settings file, protected only by file permissions.
- Not yet checked by hand: the double-click start on macOS and Windows, the certificate warning in Safari, Chrome and Firefox, and the set-up, configuration and map pages.

Map, faults and aliases:

- Faults keep only the current state: there is no history of when a fault started or ended.
- Faults do not fail builds and do not change verification results.
- The map is not aimed at thousands of services; its response time is measured on 500 services and 5,000 calls only.
- An alias is limited to 100 characters, and an alias equal to the service own name is accepted.

Distribution:

- The Maven Central publishing job and the example CI job have never run; publishing needs the owner Maven Central set-up first.
- A version published to Maven Central cannot be changed or deleted.

## Latest changes

- **0.4.1** — hardening: a sign-in lock after 5 failed attempts (15 minutes) and a registration limit of 10 per hour per client address; a `/health` route, the `contract_broker health` command and a container health check; certificate reload on the configuration page and an expiry warning at start-up; accepted host names for a reverse proxy; the set-up page shows why a database does not connect; configuration changes in the history; Spring Boot 4 projects and an optional `caCertificate` file in the Maven plugin; paged Cassandra and DynamoDB reads; pinned base images; the database TLS rule covers Cassandra nodes.
- **0.4.0** — teams own their services: the first verify or publish registers a service to the team of the token, service grants are gone (grants become ownership on upgrade), an administrator moves a service to another team, and removing a team deletes its services; without a certificate the broker serves plain HTTP on any address, team tokens and reads travel in clear, and `--http-listen` adds a plain address for token calls next to an HTTPS broker; a Teams menu, a map wrapped per team with filters, an API page, a five-section configuration page and an account page.
- **0.3.0** — six database engines (PostgreSQL, MySQL, SQLite, Cassandra, DynamoDB, Redis) and an in-memory store on loopback only; a database on another machine must use TLS, with an explicit opt-out; an outage endpoint that answers with the affected services and their severity, and a `severity` on `@ContractProvider`; an audit history of outages and broken contracts.
Older changes: [changelog](changelog.md) and the release notes in [releases](../releases/).
