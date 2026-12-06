# Business: example and Maven Central (0.2.0)

Two things help a team adopt the project: a working example of the producer and the consumer, and the Java artefacts available from Maven Central, so that a project does not need to build them.

## Example

- REQ-080 (implemented): The example POMs in `example/` run the plugin checks without a skip setting, so that the commands of the README and of `example/README.md` run the checks as written. Every command in both READMEs that needs the flag `-Dcontractbroker.skip=false` shows it.
- REQ-061 (implemented): The folder `example/` holds a Spring Boot producer that declares `@ContractServiceName`, and a Spring Boot consumer whose client is tagged `@ContractProvider` with that alias, together with its configuration. The README links to it and explains how to run it against a broker. Once both services are published, the map shows the connection (REQ-055).

## Maven Central

- REQ-060 (implemented): The release workflow publishes the Java artefacts of the project (the Maven plugin, its libraries and the other Java artefacts) to Maven Central, signed. It does so only when a release tag `v*` is pushed; ordinary pushes never publish.

## Decisions

- Publication happens only at a release, as the user asked.
- Feasible (assumption, to confirm by the owner): Maven Central accepts the project through the Sonatype Central Portal. The group `name.andrealorenzani` needs a verified namespace, which the owner proves with a DNS record on the domain `andrealorenzani.name`. Signing needs a GPG key, and the portal token and key live in the repository secrets. The owner must set these up before the first release that publishes.
- The Rust executables are not published to Maven Central; they stay on GitHub releases and in the container registry.

## Known limitations

- Until the owner completes the namespace and the key, the first release cannot publish to Maven Central; the publication step fails (assumption: the GitHub release is not blocked by it).
- The Maven Central publication (REQ-060) is written but has never run: it is proven only at the first `v*` tag.
