# Architecture

The contract broker has two parts that talk only through the broker's REST API:

1. **Broker** (Rust, repository root): a web service backed by PostgreSQL. It stores endpoint definitions (OpenAPI), client definitions (outgoing calls), external Swagger files, deployments per environment and verification results. It answers reads without a token and checks a team token on every write. From 0.1.0 it also has user accounts with four roles, a configuration page, HTTPS served by itself (plain HTTP only on a loopback address without a certificate) and a container image.
2. **Maven plugin** (Java 17 bytecode, `java/`): added to a Spring Boot 3.x project. After the build it reads the compiled classes and publishes the project's endpoints and calls. At test time it compares the project with the definitions of its counterparts and fails the build on a broken contract.

Nothing runs the application: both sides work on definitions and bytecode (static analysis).

## Component map

```mermaid
flowchart LR
  subgraph Project[Spring Boot project build]
    C[compiled classes + classpath] --> P1[publish goal, after package]
    C --> P2[verify goal, at test phase]
  end
  P1 -- "PUT endpoints, clients (team token)" --> B
  P2 -- "GET consumers, endpoints, external Swagger (no token)" --> B
  P2 -- "POST verification results (team token)" --> B
  Pipeline[CI pipeline] -- "PUT deployment (team token)" --> B
  Browser[Browser] -- "sign in, configuration page (session)" --> B
  Browser -- "read pages (reader or higher)" --> B
  Operator[Operator, shell] -- "admin commands" --> DB
  B[Broker: HTTPS or loopback HTTP, axum API, pages, sessions] --> DB[(PostgreSQL)]
```

## Sub-documents

- [Broker](architecture-broker.md): components, data model, REST API, web pages, administration.
- [Accounts and sign-in](architecture-accounts.md) (0.1.0): users, roles, passwords, sessions, the first administrator.
- [Configuration page and administration API](architecture-config-page.md) (0.1.0): pages, JSON API, rights, settings.
- [Transport and TLS](architecture-transport.md) (0.1.0): HTTPS with a certificate and key, plain HTTP on loopback only, cookie flags, start-up checks.
- [Container image](architecture-container.md) (0.1.0): Dockerfile, mounted certificate, publication to the GitHub Container Registry.
- [Maven plugin](architecture-plugin.md): modules, bytecode analysis, publication and verification flow.
- [Security](architecture-security.md): threat model, controls, secrets, input validation, supply chain.
- [Quality and dependencies](architecture-quality.md): non-functional targets, testing, CI, crates and licences.

## Main technical decisions

- Broker in Rust with axum, tokio and sqlx (PostgreSQL); the plugin in Java with ASM for bytecode, Jackson for JSON and the JDK HTTP client.
- Static analysis reads `.class` bytes from `target/classes` and the compile classpath. No class is loaded, so no static initialiser of the analysed project runs.
- External API files may be Swagger 2.0 or OpenAPI 3.0/3.1, JSON or YAML: the plugin converts them to OpenAPI 3.x before the upload, so the broker stores one format (the conversion may change types or names; users are told).
- The broker resolves counterpart versions (deployed in the environment, else latest published), so the plugin receives one answer per counterpart.
- Team tokens are random 256-bit values shown once; the broker stores only their SHA-256 hash; one active token per team (ADR-036).
- External API files declared in the POM win at verification time over the file stored in the broker, with no fallback when the declared file is unusable (ADR-034).
- From 0.1.0: accounts with the roles `untrusted`, `reader`, `writer` and `admin`; Argon2id passwords; server-side sessions in a `SameSite=Strict` cookie; CSRF checks on every session write; the rights are decided in one pure function (ADR-041 to ADR-047).
- Administration: the command line on the broker host (kept) and, from 0.1.0, the session-protected administration API that the configuration page calls (ADR-046).
- Transport (0.1.0): with a certificate and key the broker serves HTTPS itself, TLS 1.3 only, HTTP/1.1; without them it serves plain HTTP on a loopback address only and does not start on any other address; the session cookie is always `Secure` (ADR-059 to ADR-062).
- Container image: distroless non-root runtime, configuration by environment only, certificate and key mounted at run time, port 8443, published to the GitHub Container Registry at each version tag (ADR-054, ADR-055, ADR-061).
- Strict defaults: every check is `fail` unless a mode is lowered in the POM.

Each sub-document gives its decisions with the alternatives considered and the reason for the choice.
