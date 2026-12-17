# Business: usage documents and local use (0.5.0)

The README is the first thing a new user reads. In 0.5.0 it becomes a short guide: a table of contents, what the project is, the installation, and a list of very brief usage steps. Each step points to a document in `docs/` that holds every detail. The steps are copy-pasteable and lead to a working result on a local machine.

## Requirements

- REQ-123 (implemented): Local tools may use plain HTTP to `127.0.0.1`, the accepted local exception, only when the operator has switched the loopback listener on; it is off by default (REQ-044, REQ-145). The same tools also work over HTTPS on `localhost`, with the server certificate of REQ-146 and the CA certificate trusted through `caCertificate` (REQ-105). The broker, the Maven plugin, the decorations and the examples reach it in either mode; changing the scheme and the port is enough. Plain HTTP to any other machine is refused.
- REQ-148 (implemented): The README and the usage documents give the complete HTTPS start steps for a clean local machine, in this order, each copy-pasteable: start MySQL with Docker; create the local CA and server certificates (REQ-146); start the broker over HTTPS with the server certificate on `127.0.0.1` (or with the name the certificate holds); sign in, change the first password, create a team and its token; add the plugin to the POM with an `https://` broker URL and `caCertificate` pointing to the CA certificate; decorate the clients; run `mvn install`. The README states in one line the local exception: plain HTTP is accepted only to `127.0.0.1`, and only when the operator has switched it on (REQ-123, REQ-145). Test: a Rust test reads the README and the usage documents (assumption, as REQ-124 to REQ-126).
- REQ-219 (implemented, 2.1.0): The README has a chapter `Usage - Advanced topics` right after `Usage`, with four items, each one line with a link to its own document: the local stack (REQ-220), the CI for the release branch (REQ-221), the MCP endpoint (REQ-222) and the API the broker exposes (REQ-223). No setup detail is in the README. Accepted when a test reads the README, finds the chapter after `Usage`, and every link of the chapter resolves to a file in the repository.
- REQ-220 (implemented, 2.1.0; the compose file is not run end to end in continuous integration, checked by hand): A local-stack guide starts the broker, a MySQL database (the latest MySQL version, its tag written in the file) and a certificate for local use. It provides a docker compose file in the repository with every setting of the three parts configured; the compose file makes the certificate on first start, so no private key is stored in the repository (MINOR). Accepted when the compose file defines the broker and the MySQL service with the stated tag, the guide's steps run on a clean machine (by hand, as REQ-148), and no private key file is in the repository.
- REQ-221 (implemented, 2.1.0): A CI guide shows how to run the contract test only when the release branch is built. It gives one copy-pasteable CI job that enables the plugin (REQ-218) only for the release branch and states that the plugin is off in every other build. Accepted when a test reads the guide and finds the job, the enabling parameter and the release-branch condition.
- REQ-222 (implemented, 2.1.0): An MCP guide says what the MCP endpoint provides: every operation of REQ-058, REQ-059, REQ-065 and REQ-166, which are reads and writes, the token rule of each write, and how a client connects over HTTPS. Accepted when the guide names every MCP operation the broker offers and the README links it.
- REQ-223 (implemented, 2.1.0): A guide lists the API the broker exposes: the REST route families (services, versions, endpoint and client definitions, deployments, verification results, teams, map and faults, the API page, history) and the MCP endpoint, with the rule that reads are open and writes need a team token (REQ-004, REQ-006). Accepted when the guide names each route family and the README links it.

## Documentation items (no requirement)

These are checked by the Documenter and by the README run of the Principal Engineer, not by a test annotation.

- **README structure, in this order**: title and badges; table of contents; What the project is (three short parts: the broker, the Maven plugin, the Java annotations library that decorates the HTTP clients and the application; a few lines each, no database names); Installation (unchanged); Usage; Usage - Advanced topics (2.1.0, REQ-219); Documentation; Licence; the poem.
- **Usage steps** (each one a line or two, with its link):
  1. Start a database: MySQL with Docker in the README; other engines in `docs/usage-database.md`.
  2. Create the local certificate with the broker command (REQ-146), then start the broker over HTTPS on `127.0.0.1`; every setting in `docs/usage-broker.md`.
  3. Sign in, change the first password, create a team and generate its token: `docs/usage-configuration.md`.
  4. Add the plugin to the POM: `docs/usage-plugin.md` (every setting, the two goals, the token, the CA file, the branch rule).
  5. Decorate the HTTP client and the provider application: one example each in the README; every library and every case in `docs/usage-decoration.md` (Spring, Feign, Camel, HttpClient 5, Retrofit).
  6. Run `mvn install` and keep the goals from being skipped: `docs/usage-plugin.md` lists every switch that skips `verify` or `publish` and how to avoid it.
  7. Examples: `example/README.md` (Spring Boot and Camel).
- **Copy-pasteable**: every command and file in the README works without change on a clean local machine with the stated prerequisites (Docker, Java, Maven, Rust).
- **Existing `docs/usage.md`** becomes the index of the usage documents, with the details kept in the new files.
- **No development-process wording** in any of these documents.

## Decisions

- 0.6.1 (user answer, option B, MINOR): the README steps use HTTPS. Plain HTTP to `127.0.0.1` is the one accepted local exception for local tools, off by default and switched on by the operator (REQ-123), stated in one line. The certificate is made by the broker command (REQ-146), not by `openssl`, so the steps need no extra tool.
- The CA certificate is marked as a certificate authority and is the file the plugin trusts (`caCertificate`); the server certificate names `localhost` and `127.0.0.1` and is not a CA (REQ-146; a CA used as server certificate is refused by the TLS library).
- The README names MySQL with Docker only (user request); the other engines are in the database document.

## Known limitations (expected)

- The copy-paste check runs by hand or by a script on a local machine, not in continuous integration (assumption).
