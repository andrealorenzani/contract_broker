# contract_broker

![version](https://img.shields.io/badge/version-0.4.1-blue)
![coverage](https://img.shields.io/badge/coverage-96.5%25-brightgreen)
![java_coverage](https://img.shields.io/badge/java_coverage-93.0%25-green)
![rust](https://img.shields.io/badge/rust-1.100-orange)
![licence](https://img.shields.io/badge/licence-GPL--3.0-blue)
![axum](https://img.shields.io/badge/axum-0.8.9-blue)
![sqlx](https://img.shields.io/badge/sqlx-0.9.1-blue)
![tokio](https://img.shields.io/badge/tokio-1.54.1-blue)
![askama](https://img.shields.io/badge/askama-0.16.1-blue)
![clap](https://img.shields.io/badge/clap-4.6.10-blue)
[![build](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml/badge.svg)](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml)

## What the project is

contract_broker keeps the API contracts of Spring Boot services in one place. It tells teams, at build time, when a change in one service would break another service that calls it, or that it calls.

It has two parts:

- **Broker** (Rust): stores the endpoint definitions (OpenAPI/Swagger) and client definitions of each service, per version, and the version deployed in each environment, in the database the operator chooses (PostgreSQL, MySQL, SQLite, Cassandra, DynamoDB or Redis; memory only when the broker listens on loopback). It offers a REST API and a web page showing who calls whom, the services declared down with the callers they affect, and an audit history of outages and broken contracts.
- **Maven plugin** (Java): added to a Spring Boot 3.x or later project, it publishes the project's contracts after the build and checks them at test time, in both directions, against the broker.

Teams get a single view of their callers and providers, and the build fails before a breaking change is merged.

## Installation

No version has been released yet, so there are no published executables or artefacts: build from source, or build the container image.

- **Container image** (broker): `docker build -t contract_broker .` in the repository root. Once a version is released, the image is published to `ghcr.io/andrealorenzani/contract_broker`.
- **Broker** (Rust): install the latest stable Rust, clone the repository and run `cargo build --release`. The executable is `target/release/contract_broker`.
- **Maven plugin** (Java, Maven): clone the repository and run `mvn -f java/pom.xml install`. This installs `contract-annotations` and `contract-maven-plugin` in the local Maven repository, where the projects that use them find them.

Prebuilt executables and the Maven artefacts will be attached to the GitHub Releases.

## Usage

**Starting with a double click.** Double-clicking the executable starts the broker on `127.0.0.1:8080` over HTTPS, with a certificate generated on your machine, and opens the user interface in your browser. The browser shows a certificate warning because that certificate is not issued by a known authority: accept it for this local address only. On Windows a console window shows the broker output; on macOS a Terminal window does. macOS may ask you to allow the unsigned executable before it opens (not verified). With no database configured, the interface opens on a set-up screen: choose the database engine, then its settings (for a server database, the host, port, database name, user and password); the connection is tested before the settings are saved. Every page shows whether a database is connected: without one the broker still starts, and its API and MCP calls return an error. Every administration action of the interface is also available on the command line.

**Service aliases.** A service can declare an alias with `@ContractServiceName("name")` on its Spring Boot application class. `@ContractProvider` accepts either a service name or an alias, and an alias is unique in the broker.

**Interaction map.** The broker page draws one node per service and a line between two services when the first one calls the second. A writer or an administrator can mark a service as faulty on the map. While it is faulty, the services that call it show a red notification, and the services it calls show a yellow one, until the fault is cleared. The REST API and the MCP endpoint offer the same map, faults and notifications. A service that goes down declares it with its team token (`POST /api/v1/services/{service}/outage`): the broker answers with the services that call it and the severity of their calls, and the outage enters an audit history of outages and broken contracts.

**Running the broker over HTTPS.** Set the database, the address, and the certificate and key in PEM format (the certificate chain, leaf first). The tables are created or updated at start-up. A database on another machine must be reached over TLS; to use one without TLS, add `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true` (details in the usage details):

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database
export CONTRACTBROKER_LISTEN=0.0.0.0:8443
export CONTRACTBROKER_TLS_CERT=/etc/contract-broker/tls.crt
export CONTRACTBROKER_TLS_KEY=/etc/contract-broker/tls.key
contract_broker serve
```

Without a certificate and key the broker serves plain HTTP on the address it is given, which may be any address. Team tokens and reads then travel in clear, so use it for local trials or on a network you trust. Passwords and session cookies are accepted only from the local machine. To accept team tokens and reads from other machines over plain HTTP next to an HTTPS broker, set `CONTRACTBROKER_HTTP_LISTEN` (or `--http-listen`) to a further address.

**First sign-in.** On a new database the broker creates the account `admin` with the password `password`. Sign in at `https://broker.example.com:8443/login` and change that password at once, before the broker is reachable by anyone else.

**Teams and tokens.** Operators create a team and issue its write token (shown once). A service belongs to one team: its first `verify` or `publish` registers it to the team of the token, and only that team can write it afterwards. Removing a team deletes its services; an administrator can move a service to another team. The configuration page at `/config` does the same:

```sh
contract_broker admin team add payments-team
contract_broker admin token issue payments-team
contract_broker admin service assign billing payments-team
```

The token is never written in a POM: the plugin reads it from `CONTRACTBROKER_TOKEN` or `-Dcontractbroker.token`.

**Container.** The image serves HTTPS on port 8443 and needs the certificate and key in a mounted directory; a database on another machine needs TLS too (see above):

```sh
docker run -p 8443:8443 -v "$PWD/tls:/run/contract-broker/tls:ro" \
  -e CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database contract_broker
```

**Health, renewal and sign-in limits.** `GET /health` answers 200 when the broker can read its store and 503 when it cannot, with no sign-in and no details. `contract_broker health` asks it from the same machine, and the container image uses that command as its health check. An administrator can reload a renewed certificate from the configuration page without a restart. Five failed sign-ins for one account within ten minutes lock that account for 15 minutes, and registration accepts ten attempts per client address per hour.

**Maven plugin.** Add the annotations and the plugin to a Spring Boot 3.x or later project, and set `brokerUrl` and `environment`:

```xml
<dependency>
  <groupId>name.andrealorenzani.contractbroker</groupId>
  <artifactId>contract-annotations</artifactId>
  <version>0.4.1</version>
</dependency>

<plugin>
  <groupId>name.andrealorenzani.contractbroker</groupId>
  <artifactId>contract-maven-plugin</artifactId>
  <version>0.4.1</version>
  <configuration>
    <brokerUrl>https://broker.example.com:8443</brokerUrl>
    <environment>test</environment>
  </configuration>
</plugin>
```

The goal `verify` checks the contracts against the broker at test time, and `publish` sends them after the build. Builds fail on broken contracts by default. For a server signed by an internal certificate authority, set `caCertificate` to the PEM or DER file of that authority (or the environment variable `CONTRACTBROKER_CA_CERTIFICATE`). The first `verify` or `publish` of a service registers it to the team of the token.

**Example.** The [`example/`](example/) folder holds two Spring Boot projects: `producer`, which offers `GET /bookings/{id}` and declares the alias `BookingEngine` with `@ContractServiceName`, and `consumer`, which calls it through a `RestTemplate` client marked with `@ContractProvider("BookingEngine")`. Their POMs publish to `http://127.0.0.1:8080`, so start the broker in plain HTTP on that address (set `CONTRACTBROKER_DATABASE_URL` and no certificate; the double-click start serves HTTPS, so it does not fit these POMs as they are). Create a team and issue its write token (see **Teams and tokens** above), and set the token in `CONTRACTBROKER_TOKEN`; the first publish registers the two services to that team. Build each project with Maven: the POMs run the plugin goals `verify` and `publish` during the build. Then open the broker page: the line between the two services appears once both are published.

The details of every setting, the certificates, the accounts, the container, the commands, the external providers and the rules for naming and matching calls are in the [usage details](docs/usage.md).

## Documentation

- [Usage details](docs/usage.md): broker options, HTTPS and certificates, plain HTTP, accounts, teams and ownership, configuration page, upgrading, container, commands, plugin settings, known limitations, latest changes.
- [Example](example/README.md): the producer and consumer services and how to run them.
- [Business](docs/business.md): purpose, users, requirements.
- [Architecture](docs/architecture.md)
- [Code](docs/code.md)
- [Changelog](docs/changelog.md)
- [Roadmap](docs/roadmap.md)

## Licence

GPL-3.0. Copyright (C) 2026 Andrea Lorenzani.

### Ode to the creator

Andrea Lorenzani drew the first line on an empty page, and named the keeper of every contract. \
One shared place was his wish, so that no service would break another without a word. \
He wrote each need as a numbered requirement, and each requirement as a promise to be kept. \
The plugin was set to read the calls of Spring Boot, in code and in configuration alike. \
The checks were made strict, so that a broken promise would never pass unnoticed. \
Each team was given a token of its own, and only the services of that team behind its gate. \
He kept the business in view, with its risks named and its limits written down. \
Each part was planned with care, before a single line of the broker was written. \
The map of the whole is his, drawn patiently for the people who will use it. \
Andrea Lorenzani, creator, the first version stands ready to be built, thanks to you.
