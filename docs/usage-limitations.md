# Usage: known limitations

The limits of this version, grouped by area. A limit that a later version removes is listed in the [changelog](changelog.md) and in the [roadmap](roadmap.md) until it is done.

## Known limitations

Database and outages:

- Redis cluster is not supported: one Redis server only.
- The operator runs and backs up each database server. The broker does not encrypt stored data: the SQLite file, the Redis and Cassandra servers and the DynamoDB tables are not encrypted by the broker.
- The memory store keeps nothing across a restart.
- The unencrypted opt-out sends the data unencrypted across the network; the broker writes a warning at start-up while it is set.
- The DynamoDB engine has not been tested against AWS. TLS to MySQL, Redis and Cassandra is tested only against TLS-enabled containers (REQ-112). DynamoDB uses on-demand billing, so the cost of each request falls on the owner account.
- An outage marks only the direct neighbours of the service on the map and does not fail builds.
- The outage and broken-contract histories have no time limit and cannot be edited or deleted.
- Cassandra uses the operating system root certificates only, so a private certificate authority cannot secure its connections.


Transport and accounts:

- The certificate reload is on the configuration page only: there is no command-line reload, no automatic watch of the files and no automatic issuance.
- TLS 1.3 only; no client certificates; no OCSP stapling.
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response.
- Plain HTTP exists only on `127.0.0.1` and carries passwords, session cookies and tokens without encryption on that machine, so other programs of the machine can read them; Safari may refuse the session cookie on loopback plain HTTP.
- The key file check does not refuse a key only because its permission bits look wrong on a Docker Desktop bind mount; it refuses a key that other accounts can read on the system where the broker runs (REQ-149). It is not yet checked on Docker Desktop.
- On Windows a new key file gets a protected access list for the current user, and the broker refuses a key file that other accounts can read (REQ-150, 1.0.1); the Windows tests run only in CI and have not been run yet.
- The initial password `password` is public until it is changed; whoever reaches the broker first can take the `admin` account.
- Passwords, session cookies and tokens are accepted only over HTTPS or on plain HTTP from this machine; a plain connection from another machine is closed.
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
- Team removals and service reassignments are recorded in the audit history (REQ-090).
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
- Only Spring Boot 3.x and 4.x projects are analysed, with Jackson 2 or Jackson 3 annotations; Spring Boot 2.x is not supported. Spring Boot 4 is checked on a fixture project only. Kotlin is read from compiled classes; Kotlin metadata by version is still a known limit (see [roadmap](roadmap.md)).
- Annotations used as meta-annotations and calls through interface dispatch are not read; client interfaces and controllers are read only from the project's own classes.
- The breaking-change comparison does not cover enum values, nullability, cookies or non-JSON content.
- A leaked team token can write for that team's services until an administrator revokes it.
- The last publish of a service and version replaces its definitions, so a version can change without a new version number.
- Retention is off by default: until an administrator turns it on, verification runs and audit history are kept without a time limit.

Start and database:

- The launch address with its token is visible in the process list to other local users while the set-up runs.
- The Host check of the loopback plain listener and of the launcher refuses a reverse proxy that keeps the public Host header (`403 forbidden_host`) unless its host name is accepted, see [plain HTTP](usage-broker.md#plain-http).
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

Camel, Apache HttpClient 5 and Retrofit (0.5.0):

- Camel routes in YAML are read; only `camel-http` and `camel-ahc` calls are read (other components are not checked).
- When a Camel route has no `httpMethod` and no method header, the analysis takes `POST` for a route with a body and `GET` otherwise; this is an assumption, not checked on real calls.
- The response type and fields of a Camel, Apache HttpClient 5 or camel-ahc call are recorded only where the code gives a response type (REQ-181): not for Gson, `readTree`, XML and YAML routes, data format objects, Future replies or fields, so a change in a response field used by a consumer is not detected there. A call that parses only an error response type may report a break that does not affect the success response.
- The `java.net.http` (JDK) and Jersey clients are not analysed.
- Apache Camel 4.19 and later need Spring Boot 4 and JDK 21 for the starter; the analysis and the example run on Spring Boot 3.5 with the Camel 4.18 line.
