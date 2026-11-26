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

The database tables are created or updated at start-up. The other options are listed in [code](code-broker.md#running).

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080`; an IP address and a port, host names are refused |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | none; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | none; PEM private key, not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## HTTPS and certificates

- With a certificate and a key the broker serves HTTPS only, on the address it is given. Without them it serves plain HTTP on a loopback address only (`127.0.0.1`, `127.0.0.2`, `::1`), and refuses to start on any other address.
- Giving only one of the certificate and the key refuses the start-up.
- The key file must not be readable by its group or by others on Unix; otherwise the broker refuses to start (`chmod 0400`, owned by the broker's user). Docker Desktop bind mounts may show other owners or modes, so this check may refuse a valid key: fix the owner and mode of the file.
- Only TLS 1.3 is accepted. Clients that cannot speak TLS 1.3 cannot connect. Client certificates are not used.
- The certificate and key are read once at start-up. To renew them, replace the files and restart the broker; there is no reload and no automatic issuance.
- A connection has 10 seconds to finish its TLS handshake, and a client has 30 seconds to send the request headers (also while an idle kept connection waits for its next request). At most 1024 connections are open at once.
- Every HTTPS response carries `Strict-Transport-Security: max-age=31536000`: a browser that has seen it keeps using HTTPS for that site for a year after the last HTTPS response.
- The Maven plugin uses the JDK trust store: a certificate from an internal certificate authority must be added to it by hand.

## Accounts and roles

Anyone who can reach the broker can register an account through the API (`POST /api/v1/accounts`). A new account has the role `untrusted` and sees nothing until an administrator assigns another role.

| Role | Rights |
|---|---|
| `untrusted` | its own account and password only |
| `reader` | views the broker data on the web pages |
| `writer` | also manages teams, write tokens and service grants |
| `admin` | also manages users and roles, resets passwords, views the settings |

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

- The image holds no certificate, no key, no database address and no token. Mount a directory holding `tls.crt` and `tls.key` at `/run/contract-broker/tls`, read-only.
- The key must be readable by UID 65532 (the non-root user of the image) and by no other account, for example `chown 65532 tls.key` and `chmod 0400 tls.key` on the host.
- Without the mounted files the container stops at start-up and names the missing file.
- The image is built for `linux/amd64` only. Its base image is pinned by tag, not by digest.
- Renewal: replace the two files and restart the container.
- A release publishes the image with the version and `latest` tags. A new package may be private by default: its owner sets it public once in the package settings.

## Running the commands

The administration commands act on the same data as the configuration page and need the database URL.

```sh
contract_broker admin team add payments-team
contract_broker admin team grant payments-team billing
contract_broker admin team revoke payments-team billing
contract_broker admin team remove payments-team      # the name stays reserved
contract_broker admin token issue payments-team      # prints the token once
contract_broker admin token list
contract_broker admin token revoke 3
contract_broker admin user list
contract_broker admin user role ada admin
contract_broker admin user disable ada               # or: enable
printf '%s\n' "$TEMPORARY" | contract_broker admin user set-password ada
```

`set-password` reads the first line of standard input and sets a temporary password, which the user must change at the next sign-in. The typed input is not hidden.

## Teams and tokens

A team has one active write token. To replace it on the command line, revoke it and issue a new one; the old token gets 401 at once. The token is never written in a POM: the plugin reads it from `CONTRACTBROKER_TOKEN` or `-Dcontractbroker.token`.

## Using the API from scripts

Reads of the REST API need no account. Writes need one of two credentials:

- A team write token, sent as `Authorization: Bearer <token>`, for a service the team is granted (the plugin does this).
- A session of an account with the right, from a sign-in. Every write sends the session cookie, `Content-Type: application/json` and the `X-CSRF-Token` returned at sign-in. Sign-in and registration send `Content-Type: application/json` too.

```sh
curl -c jar -H 'Content-Type: application/json' https://broker.example.com:8443/api/v1/session \
  -d '{"username":"ada","password":"..."}'          # answers with "csrf_token"
curl -b jar -H 'Content-Type: application/json' -H "X-CSRF-Token: $TOKEN" \
  -X POST https://broker.example.com:8443/api/v1/admin/teams/payments-team/token
```

## Maven plugin

Add `contract-annotations` and `contract-maven-plugin` (group `name.andrealorenzani.contractbroker`, version `0.1.0`, installed locally as described in the [README](../README.md#installation)) to a Spring Boot 3.x or later project, and set `brokerUrl` and `environment` in the plugin configuration. The goal `verify` (test phase) checks the project's contracts against the broker in both directions; `publish` (package phase) sends them, from the main branch by default. Builds fail on broken contracts by default; each check can be set to `fail`, `warn` or `ignore`. The plugin refuses `http://` to a broker that is not on loopback, unless `contractbroker.allowInsecureHttp=true` is set. All settings are listed in [plugin settings](code-plugin.md#using-the-plugin).

## Naming the target of a call

Mark the provider with `@ContractProvider("name")`, on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.

## External providers

A provider that is not a service of the broker can be given a Swagger file with `externalSwaggers` (for example `<payments>src/contracts/payments.yaml</payments>`). A file declared in the POM takes precedence over the file held by the broker, and a declared file that cannot be used fails the calls.

## Path parameters

Path parameters are compared by position, not by name: `/users/{id}` and `/users/{userId}` describe the same path.

## Known limitations

Transport and accounts:

- Certificate renewal needs a restart; there is no reload and no automatic issuance.
- TLS 1.3 only; no client certificates; no OCSP stapling.
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response.
- Plain HTTP works only on loopback; Safari may refuse the session cookie there.
- The key file check may refuse a valid key on Docker Desktop bind mounts.
- The initial password `password` is public until it is changed; whoever reaches the broker first can take the `admin` account.
- Passwords and session cookies are accepted only over HTTPS or on loopback.
- Registration answers 409 for a taken name, so it reveals which names exist.
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows.
- The four roles are fixed; there is no custom role.
- Only a length rule for passwords; there is no breach check and no second factor.
- There is no login or registration rate limit.
- Accounts cannot be deleted, only disabled; the user and team lists are not paginated.
- `set-password` on the command line does not hide the typed password.
- Changes on the configuration page take effect at once, without review; settings need a restart.

Container:

- The container image is built for `linux/amd64` only; the base image is pinned by tag.
- The image has no health check.
- The first publication to the GitHub Container Registry is not yet verified; until the first release tag it is unproven.

Analysis:

- Static analysis cannot see values computed only at runtime; such calls are reported as unresolved, not skipped.
- Constant values are followed to a depth of 3; deeper URL constructions are reported as unresolved.
- Strict defaults can block a build on an external provider until the provider is declared or a Swagger file is attached.
- An external provider with no file declared in the POM is validated only if the broker holds a file for that service and exact version.
- `verify` reads only the declared files of the providers the build calls; `publish` catches the other broken files.
- Only Spring Boot 3.x or later projects are analysed; Spring Boot 2.x is not supported, and Spring Boot 4 is not tested yet. Kotlin is not tested.
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes.
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content.
- A leaked team token can write for that team's services until an administrator revokes it.
- The last publish of a service and version replaces its definitions, so a version can change without a new version number.
- The broker has no pagination of the REST API, no health route and no retention of verification runs.

## Latest changes

- **0.1.0** — accounts with four roles and a sign-in, a configuration page for teams, tokens, users and settings, HTTPS served by the broker with a certificate and key, plain HTTP only on loopback, a container image, and new administration commands for users.
- **0.0.1** — first version: the broker (REST API, read-only web page, PostgreSQL storage, team tokens) and the Maven plugin (`verify` and `publish` of Spring Boot 3.x or later contracts, checks in both directions).

Older changes: [changelog](changelog.md) and the release notes in [releases](../releases/).
