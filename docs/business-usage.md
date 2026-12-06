# Business: usage documents and local use (0.5.0)

The README is the first thing a new user reads. In 0.5.0 it becomes a short guide: a table of contents, what the project is, the installation, and a list of very brief usage steps. Each step points to a document in `docs/` that holds every detail. The steps are copy-pasteable and lead to a working result on a local machine.

## Requirements

- REQ-123 (implemented): Everything that runs on the local machine works both over plain HTTP and over HTTPS on `localhost`. The broker serves HTTPS on loopback with the certificate and key the operator gives it. The Maven plugin, the decorations and the examples reach it in either mode; in HTTPS mode the plugin trusts the local certificate through `caCertificate` (REQ-105). Changing the scheme, the port and that one setting is enough.

## Documentation items (no requirement)

These are checked by the Documenter and by the README run of the Principal Engineer, not by a test annotation.

- **README structure, in this order**: title and badges; table of contents; What the project is (three short parts: the broker, the Maven plugin, the Java annotations library that decorates the HTTP clients and the application; a few lines each, no database names); Installation (unchanged); Usage; Documentation; Licence; the poem.
- **Usage steps** (each one a line or two, with its link):
  1. Start a database: MySQL with Docker in the README; other engines in `docs/usage-database.md`.
  2. Start the broker with the minimal set-up: plain HTTP on `127.0.0.1`; every setting and set-up, including TLS, in `docs/usage-broker.md`.
  3. Sign in, change the first password, create a team and generate its token: `docs/usage-configuration.md`.
  4. Add the plugin to the POM: `docs/usage-plugin.md` (every setting, the two goals, the token, the CA file, the branch rule).
  5. Decorate the HTTP client and the provider application: one example each in the README; every library and every case in `docs/usage-decoration.md` (Spring, Feign, Camel, HttpClient 5, Retrofit).
  6. Run `mvn install` and keep the goals from being skipped: `docs/usage-plugin.md` lists every switch that skips `verify` or `publish` and how to avoid it.
  7. Examples: `example/README.md` (Spring Boot and Camel).
- **Copy-pasteable**: every command and file in the README works without change on a clean local machine with the stated prerequisites (Docker, Java, Maven, Rust).
- **Existing `docs/usage.md`** becomes the index of the usage documents, with the details kept in the new files.
- **No development-process wording** in any of these documents.

## Decisions

- The README steps use plain HTTP on `127.0.0.1` (MINOR): the simplest copy-pasteable path, and the same one the example already uses. HTTPS on localhost is documented with a certificate made by `openssl` in the same steps of `docs/usage-broker.md` (MINOR), not by the broker: the broker still never generates a certificate, the double-click launcher excepted (REQ-046).
- The self-signed certificate for localhost has its subject alternative name set to `localhost` and `127.0.0.1`, and is marked as a CA, so that the plugin can trust it as its CA file (assumption; the Principal Engineer confirms it on a real build).
- The README names MySQL with Docker only (user request); the other engines are in the database document.

## Known limitations (expected)

- The copy-paste check runs by hand or by a script on a local machine, not in continuous integration (assumption).
