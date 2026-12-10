# Business: example and Maven Central (0.2.0)

Two things help a team adopt the project: a working example of the producer and the consumer, and the Java artefacts available from Maven Central, so that a project does not need to build them.

## Example

- REQ-080 (implemented): The example POMs in `example/` run the plugin checks without a skip setting, so that the commands of the README and of `example/README.md` run the checks as written. Every command in both READMEs that needs the flag `-Dcontractbroker.skip=false` shows it.
- REQ-061 (implemented): The folder `example/` holds a Spring Boot producer that declares `@ContractServiceName`, and a Spring Boot consumer whose client is tagged `@ContractProvider` with that alias, together with its configuration. The README links to it and explains how to run it against a broker. Once both services are published, the map shows the connection (REQ-055).

## Maven Central

- REQ-060 (implemented): The release workflow publishes the Java artefacts of the project (the Maven plugin, its libraries and the other Java artefacts) to Maven Central, signed. It does so only when a release tag `v*` is pushed; ordinary pushes never publish.

## Decisions

- Publication happens only at a release, as the user asked.
- Done: Maven Central accepts the project through the Sonatype Central Portal. The group `name.andrealorenzani` needs a verified namespace, which the owner proves with a DNS record on the domain `andrealorenzani.name`. Signing needs a GPG key, and the portal token and key live in the repository secrets. The owner set these up; the Java artefacts of 1.2.2, the Gradle plugin included, are on Maven Central.
- The Rust executables are not published to Maven Central; they stay on GitHub releases and in the container registry.

## Known limitations


## Requirements (1.1.0)

- REQ-176 (implemented): The example projects in `example/` (Spring Boot producer and consumer, and the Camel pair of REQ-122) default to HTTPS on the broker's default port, and trust the broker's certificate through the plugin setting of REQ-154 (or the JDK trust store when the certificate is in it). `example/README.md` and the README give the steps for this default. Accepted when every example runs its checks against a broker started with the defaults of the usage steps, and a test reads the example settings and finds no `http://` broker address.

## Decisions (1.1.0)

- The examples follow the HTTPS defaults of REQ-043, REQ-145 and REQ-148 (MINOR); no example is added, and the Gradle example stays out of 1.1.0 (it needs a Gradle download and a layout choice).

## Requirements (2.0.1)

- REQ-203 (implemented): No document says that the Java artefacts, the Gradle plugin included, are missing from Maven Central. The README, the project page and the usage documents state the Maven Central versions as published. Accepted when a test reads the README, the documents and the project page sources and finds no such statement, and the README snippets show the Gradle plugin as available on Maven Central.

## Decisions (2.0.1)

- The Gradle plugin is on Maven Central (checked on 2026-12-10: the Java artefacts, the Gradle plugin and its marker, version 1.2.2). The earlier statements that it is "not on Maven Central yet" were wrong and are removed (owner's request, MINOR on wording only).
