# contract_broker

![version](https://img.shields.io/badge/version-0.5.0-blue)
![coverage](https://img.shields.io/badge/coverage-96.5%25-brightgreen)
![java_coverage](https://img.shields.io/badge/java_coverage-92.9%25-green)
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
- [Documentation](#documentation)
- [Licence](#licence)

## What the project is

contract_broker keeps the API contracts of Spring Boot services in one place. It tells teams, at build time, when a change in one service would break another service that calls it, or that it calls.

It has three parts:

- **Broker** (Rust): keeps the contracts of each service, per version, and the version deployed in each environment; it offers a REST API and a web page that shows who calls whom and which services are down.
- **Maven plugin** (Java): added to a Spring Boot 3.x or later project, it publishes the project's contracts after the build and checks them at test time, in both directions, against the broker.
- **Annotations library** (Java, `contract-annotations`): two annotations that name a service and the provider of its HTTP calls, so that the plugin knows where each call goes.

Teams get a single view of their callers and providers, and the build fails before a breaking change is merged.

## Installation

No GitHub Release is published yet: until one is, build from source, or build the container image.

- **Container image** (broker): `docker build -t contract_broker .` in the repository root. Once a version is released, the image is published to `ghcr.io/andrealorenzani/contract_broker`.
- **Broker** (Rust): install the latest stable Rust, clone the repository and run `cargo build --release`. The executable is `target/release/contract_broker`.
- **Maven plugin** (Java, Maven): clone the repository and run `mvn -f java/pom.xml install`. This installs `contract-annotations` and `contract-maven-plugin` in the local Maven repository, where the projects that use them find them.

Prebuilt executables and the Maven artefacts will be attached to the GitHub Releases.

## Usage

The steps below run a broker on your machine over plain HTTP and publish one service to it. Prerequisites: Docker, Java 17 or later, Maven and Rust. Each step links to the document that holds every detail; the whole list is in the [usage documents](docs/usage.md).

1. **Start a database**: MySQL 8 in Docker, on the loopback address only ([database](docs/usage-database.md)).

   ```sh
   docker run -d --name contract-broker-mysql -p 127.0.0.1:3306:3306 \
     -e MYSQL_ROOT_PASSWORD=change-me mysql:8
   ```

2. **Start the broker** in plain HTTP on `127.0.0.1:8080`, from the repository root ([broker](docs/usage-broker.md)).

   ```sh
   cargo build --release
   export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
   ./target/release/contract_broker serve
   ```

3. **Sign in, change the password, create a team and its token** ([configuration](docs/usage-configuration.md)). Open `http://127.0.0.1:8080/login`, sign in as `admin` with `password`, and set a new password at once. Then, in a second terminal in the repository root:

   ```sh
   export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
   ./target/release/contract_broker admin team add demo
   ./target/release/contract_broker admin token issue demo
   export CONTRACTBROKER_TOKEN=paste-the-token-printed-above
   ```

   The token is printed once.

4. **Add the plugin to the POM** ([plugin](docs/usage-plugin.md)). Install the libraries first, as in [Installation](#installation).

   ```xml
   <dependency>
     <groupId>name.andrealorenzani.contractbroker</groupId>
     <artifactId>contract-annotations</artifactId>
     <version>0.5.0</version>
   </dependency>

   <plugin>
     <groupId>name.andrealorenzani.contractbroker</groupId>
     <artifactId>contract-maven-plugin</artifactId>
     <version>0.5.0</version>
     <configuration>
       <brokerUrl>http://127.0.0.1:8080</brokerUrl>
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

5. **Decorate the HTTP client and the provider application** ([decoration](docs/usage-decoration.md)). The provider takes an alias, and the client names its provider:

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

6. **Run `mvn install`** in the project, with the token exported in the same terminal. It runs `verify` and `publish`; `publish` acts only on the `main` branch. The switches that skip a goal, and how to avoid them, are in [goals that are skipped](docs/usage-plugin.md#goals-that-are-skipped).

   ```sh
   mvn install
   ```

7. **Examples**: [example/](example/README.md) holds two Spring Boot services and two Apache Camel services that publish in the same way.

## Documentation

- [Usage](docs/usage.md): every usage step in detail, the broker options, HTTPS, accounts, the plugin, the decorations, the known limitations and the latest changes.
- [Example](example/README.md): the Spring Boot and Apache Camel services and how to run them.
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
