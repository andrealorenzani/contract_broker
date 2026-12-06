# Usage: upgrading and latest changes

## Latest changes

- **0.6.0** — Apache Camel 4 projects without Spring Boot and Camel routes written in XML are analysed by the Maven plugin; Spring Boot 3 projects with Camel 3 stop the build with a clear message; a splash screen per version is shown once per browser; community documents on GitHub and a project page with transparent pictures.
- **0.5.0** — the Maven plugin analyses Apache Camel 4 routes and REST DSL endpoints, Apache HttpClient 5 and Retrofit calls; HTTP and HTTPS on `localhost` are documented and checked, with the plugin's `caCertificate` file; an example of Camel producer and consumer; the README is a short guide and the usage details are in these documents.
- **0.4.2** — the continuous integration checks the Java dependencies for known advisories, and the Guava library of the Maven plugin is pinned to a version without the known advisory.
- **0.4.1** — hardening: a sign-in lock after 5 failed attempts (15 minutes) and a registration limit of 10 per hour per client address; a `/health` route, the `contract_broker health` command and a container health check; certificate reload on the configuration page and an expiry warning at start-up; accepted host names for a reverse proxy; the set-up page shows why a database does not connect; configuration changes in the history; Spring Boot 4 projects and an optional `caCertificate` file in the Maven plugin; paged Cassandra and DynamoDB reads; pinned base images; the database TLS rule covers Cassandra nodes.

Older changes: [changelog](changelog.md) and the release notes in [releases](../releases/).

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

