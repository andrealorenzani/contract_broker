# Usage: upgrading and latest changes

## Latest changes

- **1.2.0** — the service page with a test badge, the last five runs and the full run list; `Add external API` and external providers declared in bulk; retention of verification runs and audit history, off by default; paging of the lists.
- **1.1.0** — a redesigned interface: a side menu per entry, six Configuration areas, History areas with their own addresses, a service page with the fault form and the verification results, a view-only API reference; fault severity and description in REST, MCP and the command line; response fields recorded for HttpClient 5 and Camel calls where the code gives a response type; the examples use HTTPS on the default port; one cargo feature per database engine. Breaking: see upgrading to 1.1.0.
- **1.0.2** — a document uploaded with too many nested levels is refused instead of being accepted; a security update of a JSON library.
- **1.0.1** — certificate form and renewal on the configuration page; plain HTTP off by default and only to `127.0.0.1`; a Gradle plugin; Camel 3 standalone, Camel YAML routes, `camel-ahc` and Kotlin analysed; trusted proxies and a per-address sign-in limit; outages declared through MCP.
- **0.6.1** — every connection that leaves the machine is encrypted: the broker serves HTTPS only and has no plain listener for other machines; plain HTTP stays only on `127.0.0.1`, when asked with `--http-listen`; the new command `contract_broker certificate` makes a certificate authority and a server certificate signed by it, with their keys; the Maven plugin accepts a plain `http://` broker URL only to `127.0.0.1`.
- **0.6.0** — Apache Camel 4 projects without Spring Boot and Camel routes written in XML are analysed by the Maven plugin; Spring Boot 3 projects with Camel 3 stop the build with a clear message; a splash screen per version is shown once per browser; community documents on GitHub and a project page with transparent pictures.
- **0.5.0** — the Maven plugin analyses Apache Camel 4 routes and REST DSL endpoints, Apache HttpClient 5 and Retrofit calls; HTTP and HTTPS on `localhost` are documented and checked, with the plugin's `caCertificate` file; an example of Camel producer and consumer; the README is a short guide and the usage details are in these documents.
- **0.4.2** — the continuous integration checks the Java dependencies for known advisories, and the Guava library of the Maven plugin is pinned to a version without the known advisory.
- **0.4.1** — hardening: a sign-in lock after 5 failed attempts (15 minutes) and a registration limit of 10 per hour per client address; a `/health` route, the `contract_broker health` command and a container health check; certificate reload on the configuration page and an expiry warning at start-up; accepted host names for a reverse proxy; the set-up page shows why a database does not connect; configuration changes in the history; Spring Boot 4 projects and an optional `caCertificate` file in the Maven plugin; paged Cassandra and DynamoDB reads; pinned base images; the database TLS rule covers Cassandra nodes.

Older changes: [changelog](changelog.md) and the release notes in [releases](../releases/).

## Upgrading to 1.2.0

- The database is migrated at the first start: a table keeps the latest run of each consumer and provider, filled from the existing runs, and a table holds the retention settings.
- Retention is off after the upgrade: nothing is deleted until an administrator turns it on at `/config/retention`.
- The `undeclaredProvider` build option is retired: a build that sets it gets a warning and the setting is ignored.

## Upgrading to 1.1.0

- Breaking: a broker reached over the network refuses MCP clients unless the name or address they use is in the accepted host names of the HTTPS listener. Add the name that other machines use before they connect (see [broker](usage-broker.md)).
- Breaking: a DynamoDB endpoint that is not a loopback address must use `https://`. A plain one is refused at set-up and at start-up, unless the database opt-out `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true` is set (see [database](usage-database.md)).
- A signed-out visit to `/config` goes to the sign-in page; `/history` opens the outages area.
- `contract_broker admin fault list` has two new columns, the severity and the description. A fault set without a severity is `HIGH`.
- The examples default to HTTPS on the broker's default port and trust the broker's certificate through `CONTRACTBROKER_CA_CERTIFICATE` (see [example](../example/README.md)).
- The response fields of HttpClient 5, `camel-http` and `camel-ahc` calls are checked where the code gives a response type; a removed response field can now fail `verify` for these calls.
- Cargo features: the default build still includes every database engine; a build can leave out the engines it does not need.

## Upgrading to 1.0.1

- Breaking: a key file readable by its group or by others stops the start; make it owner-only (`chmod 0400`).
- `contract_broker certificate --force` re-issues an expired or expiring authority with the same key and name; clients take the new `ca.crt`.
- The certificate reload route is `POST /api/v1/admin/certificates/reload`.
- Trusted proxies (`trusted_proxies`, empty by default) and a per-address sign-in limit are new; an administrator is never locked by the account rule (see [broker](usage-broker.md)).
- New: the Gradle plugin, Apache Camel 3 standalone, Camel YAML routes, `camel-ahc` calls, Kotlin compiled classes, a comma-separated `caCertificate` list and an outage declared through MCP (`declare_outage`).

## Upgrading to 0.6.1

- Breaking: the broker no longer starts without a certificate and key. Run `contract_broker certificate` (or set `CONTRACTBROKER_TLS_CERT` and `CONTRACTBROKER_TLS_KEY` to a server certificate and key of your own); the server pair made by the command is found without a setting in the `tls` folder next to the settings file.
- A plain address that is not `127.0.0.1` (`--http-listen`, `CONTRACTBROKER_HTTP_LISTEN` or the settings file, including a value of 0.4.0 to 0.6.0) stops the start with a message. Other machines use `https://`.
- A certificate past its end stops the start: renew the server pair with `contract_broker certificate --force`, which keeps the authority and `ca.crt`. A server certificate made by the command lasts 365 days by default.
- The container needs the mounted certificate and key; the empty-variables way to plain HTTP is gone.
- Maven builds: change `brokerUrl` to `https://` and set `caCertificate` to the authority file `ca.crt` for the local certificates; `http://localhost` and any plain URL to another host stop the build. Plain `http://127.0.0.1` is still accepted.

## Upgrading to 0.4.1

- Sign-in and registration limits are on by default and have no setting. Registration counts attempts per client address, 10 per hour: a build that registers many new services at once from one address can reach the limit until the hour passes.
- Behind a reverse proxy that keeps the public Host name, list that name in the accepted host names on the configuration page (see [plain HTTP](usage-broker.md#plain-http)).
- Cassandra: the database TLS rule now covers every node that the driver finds from a contact point. A cluster that does not speak TLS needs the opt-out `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, and the broker then writes a warning at start-up.
- At start-up the broker removes the documents and chunks of failed publications that no stored version refers to; no action is needed.
- Configuration changes are written to the history from this version; earlier changes are not recorded.
- Container: the base images are pinned by digest, and the image has a health check that the container engine reports.
- Certificate: the broker warns at start-up when the certificate expires within 30 days; a renewed certificate can be reloaded on the configuration page instead of restarting.
- Plugin: the optional `caCertificate` setting (see [Maven plugin](usage-plugin.md)); the plugin libraries are relocated, with no change to its settings; Spring Boot 4 projects are read.
- `admin user set-password` reads the password without showing it; a piped password still works.
- Two broker instances that share one PostgreSQL database serve the same services; one instance needs no change.

## Upgrading to 0.4.0

- Service grants become ownership on the first start. On SQL databases each service goes to the team with the lowest id among the teams granted to it; on key-value databases (Redis, DynamoDB, Cassandra) to the team with the first name in byte order. A service with no grant stays unowned until a team registers it.
- The grant commands and routes are gone: `admin team grant`, `admin team revoke`, and `PUT` and `DELETE /api/v1/admin/teams/{team}/services/{service}`. A token is revoked with `admin token revoke`.
- A plugin of 0.3.0 cannot write a new or an unowned service: upgrade the plugin with the broker, so that its first `verify` or `publish` registers the service.
- Cassandra: on the first open the records of the earlier release move into one partition, `core`. Stop the older broker first; the move is not atomic and is safe to run again.
- DynamoDB: the database role needs `dynamodb:ConditionCheckItem`, besides the table rights.
- Without a certificate the broker now serves plain HTTP on any address: check the network before starting it that way (see [plain HTTP](usage-broker.md#plain-http)).

