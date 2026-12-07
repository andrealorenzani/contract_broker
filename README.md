# contract_broker

![version](https://img.shields.io/badge/version-1.0.1-blue)
![coverage](https://img.shields.io/badge/coverage-96.1%25-brightgreen)
![java_coverage](https://img.shields.io/badge/java_coverage-88.0%25-green)
![rust](https://img.shields.io/badge/rust-1.100-orange)
![licence](https://img.shields.io/badge/licence-GPL--3.0-blue)
![axum](https://img.shields.io/badge/axum-0.8.9-blue)
![sqlx](https://img.shields.io/badge/sqlx-0.9.1-blue)
![tokio](https://img.shields.io/badge/tokio-1.54.1-blue)
![askama](https://img.shields.io/badge/askama-0.16.1-blue)
![clap](https://img.shields.io/badge/clap-4.6.10-blue)
[![build](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml/badge.svg)](https://github.com/andrealorenzani/contract_broker/actions/workflows/build.yml)

## Contents

- [What the project is](#what-the-project-is)
- [Installation](#installation)
- [Usage](#usage)
- [Latest changes](#latest-changes)
- [Documentation](#documentation)
- [Licence](#licence)

## What the project is

contract_broker keeps the API contracts of Spring Boot services in one place. It tells teams, at build time, when a change in one service would break another service that calls it, or that it calls.

It has three parts:

- **Broker** (Rust): keeps the contracts of each service, per version, and the version deployed in each environment; it offers a REST API and a web page that shows who calls whom and which services are down.
- **Maven plugin** (Java): added to a Spring Boot 3.x or 4.x project or to an Apache Camel 3 or 4 project, it reads the Java and Kotlin compiled classes, publishes the project's contracts after the build and checks them at test time, in both directions, against the broker.
- **Gradle plugin** (Java): the same contract checks for Gradle builds, published to Maven Central.
- **Annotations library** (Java, `contract-annotations`): two annotations that name a service and the provider of its HTTP calls, so that the plugin knows where each call goes.

Teams get a single view of their callers and providers, and the build fails before a breaking change is merged.

## Installation

Prebuilt executables for Linux, macOS and Windows, and the Java artefacts zip, are published on the [GitHub Releases page](https://github.com/andrealorenzani/contract_broker/releases) with each release. Building from source, as described below, is the alternative.

- **Container image** (broker): `docker build -t contract_broker .` in the repository root. Once a version is released, the image is published to `ghcr.io/andrealorenzani/contract_broker`.
- **Broker** (Rust): install the latest stable Rust, clone the repository and run `cargo build --release`. The executable is `target/release/contract_broker`.
- **Maven plugin** (Java, Maven): clone the repository and run `mvn -f java/pom.xml install`. This installs every Java module, among them `contract-annotations`, `contract-maven-plugin` and the Gradle plugin, in the local Maven repository, where the projects that use them find them.

Prebuilt executables and the Maven artefacts will be attached to the GitHub Releases.

## Usage

The steps below run a broker on your machine over HTTPS and publish one service to it. Prerequisites: Docker, Java 17 or later, Maven and Rust. Each step links to the document that holds every detail; the whole list is in the [usage documents](docs/usage.md). Every connection that leaves the machine is encrypted: the broker serves HTTPS only. Plain HTTP is off by default; when the operator switches it on, it is accepted only to `127.0.0.1`, for tools on the same machine.

1. **Start a database**: MySQL 8 in Docker, on the loopback address only ([database](docs/usage-database.md)).

   ```sh
   docker run -d --name contract-broker-mysql -p 127.0.0.1:3306:3306 \
     -e MYSQL_ROOT_PASSWORD=change-me mysql:8
   ```

2. **Make the local certificates** with the broker command, from the repository root ([certificates](docs/usage-broker.md#the-certificate-command)). It writes a certificate authority (`ca.crt`, the file that clients trust, and its private key) and a server certificate for `localhost` and `127.0.0.1` signed by it, with its private key. The keys are readable by you only. The server certificate lasts 365 days: before it ends, renew it from the certificate form on the configuration page, which reloads it without a restart, or run the same command with `--force` and restart the broker.

   ```sh
   cargo build --release
   ./target/release/contract_broker certificate \
     --ca local-tls/ca.crt --ca-key local-tls/ca.key \
     --certificate local-tls/broker.crt --key local-tls/broker.key
   ```

3. **Start the broker** over HTTPS on `127.0.0.1:8080` ([broker](docs/usage-broker.md)).

   ```sh
   export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
   ./target/release/contract_broker serve --tls-cert local-tls/broker.crt --tls-key local-tls/broker.key
   ```

4. **Sign in, change the password, create a team and its token** ([configuration](docs/usage-configuration.md)). Open `https://127.0.0.1:8080/login`, accept the browser's warning about the local certificate (or trust `local-tls/ca.crt` in the browser), sign in as `admin` with `password`, and set a new password at once. Then, in a second terminal in the repository root:

   ```sh
   export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
   ./target/release/contract_broker admin team add demo
   ./target/release/contract_broker admin token issue demo
   export CONTRACTBROKER_TOKEN=paste-the-token-printed-above
   ```

   The token is printed once.

5. **Add the plugin to the POM** ([plugin](docs/usage-plugin.md)). Install the libraries first, as in [Installation](#installation). The `brokerUrl` must start with `https://`; a plain `http://` URL is accepted only for `127.0.0.1`, and only when the broker has plain HTTP switched on. The `caCertificate` is the authority file `ca.crt` of step 2, not the server certificate; it may hold a comma-separated list of files.

   ```xml
   <dependency>
     <groupId>name.andrealorenzani.contractbroker</groupId>
     <artifactId>contract-annotations</artifactId>
     <version>1.0.1</version>
   </dependency>

   <plugin>
     <groupId>name.andrealorenzani.contractbroker</groupId>
     <artifactId>contract-maven-plugin</artifactId>
     <version>1.0.1</version>
     <configuration>
       <brokerUrl>https://127.0.0.1:8080</brokerUrl>
       <caCertificate>/path/to/contract_broker/local-tls/ca.crt</caCertificate>
       <environment>test</environment>
     </configuration>
     <executions>
       <execution>
         <goals>
           <goal>verify</goal>
           <goal>publish</goal>
         </goals>
       </execution>
     </executions>
   </plugin>
   ```

   In a Gradle build, use the Gradle plugin instead. Add `mavenCentral()` to `pluginManagement` in `settings.gradle`, then apply the plugin in `build.gradle`:

   ```groovy
   pluginManagement {
     repositories {
       mavenCentral()
     }
   }
   ```

   ```groovy
   plugins {
     id 'name.andrealorenzani.contractbroker' version '1.0.1'
   }
   ```

6. **Decorate the HTTP client and the provider application** ([decoration](docs/usage-decoration.md)). The provider takes an alias, and the client names its provider:

   ```java
   @SpringBootApplication
   @ContractServiceName("BookingEngine")
   public class ProducerApplication {
     public static void main(String[] args) {
       SpringApplication.run(ProducerApplication.class, args);
     }
   }
   ```

   ```java
   @Bean
   @ContractProvider("BookingEngine")
   RestTemplate bookings() {
     return new RestTemplate();
   }
   ```

7. **Run `mvn install`** in the project, with the token exported in the same terminal. It runs `verify` and `publish`; `publish` acts only on the `main` branch. The switches that skip a goal, and how to avoid them, are in [goals that are skipped](docs/usage-plugin.md#goals-that-are-skipped).

   ```sh
   mvn install
   ```

8. **Examples**: [example/](example/README.md) holds two Spring Boot services and two Apache Camel services that publish in the same way.

## Latest changes

- **1.0.1** — the configuration page has the certificate form: renew and reload the certificate without a restart; `contract_broker certificate --force` re-issues an expired or expiring authority; plain HTTP is off by default and only to `127.0.0.1`; a Gradle plugin on Maven Central; Apache Camel 3 standalone, Camel YAML routes, `camel-ahc` calls and Kotlin compiled classes are analysed; `caCertificate` takes a comma-separated list; trusted proxies and a per-address sign-in limit; an outage can be declared through MCP. Breaking: a key file readable by its group or by others stops the start.
- **0.6.1** — every connection that leaves the machine is encrypted: the broker serves HTTPS only and does not start without a certificate; plain HTTP is kept only on `127.0.0.1`; the new `contract_broker certificate` command makes a certificate authority and a server certificate; the Maven plugin requires `https://` except for `127.0.0.1`; the project page has a Security section. Breaking: a plain `http://` broker URL other than `127.0.0.1` stops the build, and clients take the `ca.crt` file.
- **0.6.0** — Apache Camel 4 projects without Spring Boot and Camel routes written in XML are analysed by the Maven plugin; Spring Boot 3 projects with Camel 3 stop the build with a clear message; a splash screen per version is shown once per browser; community documents on GitHub and a project page with transparent pictures.

Older changes: [changelog](docs/changelog.md) and the release notes in [releases](releases/).

## Documentation

- [Usage](docs/usage.md): every usage step in detail, the broker options, HTTPS, accounts, the plugin, the decorations, the known limitations and the latest changes.
- [Example](example/README.md): the Spring Boot and Apache Camel services and how to run them.
- [Business](docs/business.md): purpose, users, requirements.
- [Architecture](docs/architecture.md)
- [Code](docs/code.md)
- [Changelog](docs/changelog.md)
- [Roadmap](docs/roadmap.md)
- Community: [Contributing](CONTRIBUTING.md), [Code of conduct](CODE_OF_CONDUCT.md), [Security policy](SECURITY.md), [Getting help](SUPPORT.md).

## Licence

GPL-3.0. Copyright (C) 2026 Andrea Lorenzani.

### Ode to the creator

Andrea Lorenzani drew the first line on an empty page, and built a keeper for every contract. \
One shared broker was his wish, so that no service would break another without a word. \
He set the Maven plugin to read Spring Boot and Apache Camel routes, in code and in XML alike. \
The calls of HttpClient and Retrofit were read as well, so that no promise slipped by unseen. \
He made every connection that leaves the machine encrypted, and the broker starts only with its certificate. \
He gave the project a command that makes a certificate authority, so that the road is safe for all. \
He wrote the business down with its requirements and its limits, so that everyone could see them. \
He opened the way to others with community documents, examples and a project page for all to read. \
Each release came with notes and a changelog, and a splash screen greeted each new version once. \
Andrea Lorenzani, creator, version 1.0.0 is open, and the contracts are kept, thanks to you.
