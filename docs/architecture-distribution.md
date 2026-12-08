# Architecture: example and Maven Central (0.2.0)

Business rules: [example and Maven Central](business-distribution.md) (REQ-060, REQ-061). Decisions: ADR-080, ADR-081.

## Example (`example/`)

- Two independent Spring Boot 3.x Maven projects: `example/producer` (declares `@ContractServiceName("BookingEngine")` on its application class and publishes its endpoints and clients) and `example/consumer` (its `RestTemplate` bean is tagged `@ContractProvider("BookingEngine")`, and its `application.properties` holds the broker address).
- Each project has its own `pom.xml` pinned to the release of the Maven plugin and of `contract-annotations` (version 0.2.0). `scripts/version.sh` updates these POMs too (a new place that shows the version).
- Not part of the `java/` reactor: its Spring Boot dependencies and its code are outside the coverage gate (ADR-081).
- The example README (in `example/`) explains: start a broker, set `CONTRACTBROKER_TOKEN` per team, run `mvn package` in the producer (publishes), run `mvn test` in the consumer (verifies), open the map.
- CI: a job compiles and packages both projects against the reactor artefacts installed locally (`mvn -f java/pom.xml install -DskipTests`). It does not run a broker; an end-to-end run is a manual check (roadmap: automated).

## Maven Central

Answer: possible. Maven Central accepts the artefacts through the Sonatype Central Portal (`central.sonatype.com`). The Portal publishes with the `central-publishing-maven-plugin` (0.12.0, Apache-2.0), which uploads a signed bundle with checksums and, with `autoPublish`, publishes it without a manual step.

What is published (groupId `name.andrealorenzani.contractbroker`, version of the release, never `-SNAPSHOT`): the parent POM `contract-broker-parent`, `contract-annotations`, `contract-core`, `contract-broker-client`, `contract-analysis` and `contract-maven-plugin` (the plugin). Each artefact has its sources jar, its javadoc jar and an ASCII-armoured GPG signature. The Rust executables and the container image are not published there.

Requirements checked (Central publishing rules):

- Namespace `name.andrealorenzani` verified in the Portal: the domain `andrealorenzani.name` must show a TXT record with the verification key the Portal gives. Owner action.
- Signing with a GPG primary key; the public key sent to a key server (keyserver.ubuntu.com, keys.openpgp.org or pgp.mit.edu).
- POM metadata: name, description, URL, licence (present in the parent POM), and developers and SCM (not present yet: to add to the parent POM).
- Versions are immutable on Central: a published version cannot be replaced, so a failed release needs a new version.

### What the owner must set up before the first release that publishes

1. Sign in at `central.sonatype.com`, add the namespace `name.andrealorenzani`, and create the TXT record it shows on `andrealorenzani.name`; wait for "verified".
2. Generate a user token in the Portal (its username and password are not the account's).
3. Create a GPG key (primary key), publish its public key to a key server.
4. In the GitHub repository secrets, add `CENTRAL_USERNAME` and `CENTRAL_PASSWORD` (the token), `GPG_PRIVATE_KEY` (armoured export) and `GPG_PASSPHRASE`.
5. Confirm that the release tag `v0.2.0` is the trigger (no other owner action; ordinary pushes never publish).

Until these are done the publish job fails at the start on a tag; the executables and the Maven repository zip of the release are not affected (assumption: the GitHub release job does not wait for it).

### Pipeline (ADR-080)

- A Maven profile `central` in the parent POM adds the publishing plugin (`publishingServerId` `central`, `autoPublish` true, `waitUntil` published), `maven-gpg-plugin` (loopback pinentry), `maven-source-plugin` and `maven-javadoc-plugin`. The profile is active only when CI selects it.
- A CI job `maven-central` runs only for a tag `v*`, after the Java and Rust jobs succeed, with `mvn -f java/pom.xml deploy -P central`. Its secrets are in that job only.
- Ordinary pushes keep the file-based staging deployment used today.

## Decisions

- Central Portal rather than the legacy hosted service: the Portal is the documented path for new namespaces; the legacy service was not checked (ADR-080).
- Publish only on `v*` tags: the business rule (REQ-060); a version cannot be re-published, so no publish on `main`.
- Example outside the reactor: keeps the Spring Boot dependencies out of the Java build and the coverage gate (ADR-081).
- Plugin metadata (developers, SCM) added to the parent POM rather than each module: one place to check.

## Known limitations

- Maven Central publication cannot be tested from the repository before the owner's namespace and key exist; the first real check is the first tag.
- Maven 4 is not supported by the Central publishing plugin (its documented known issue): the build keeps Maven 3.9.x for the release job.
- The example needs a running broker and a team token to show the map; no automated end-to-end test in 0.2.0.

## Examples and image (1.1.0, planned)

- Examples over HTTPS (REQ-176, ADR-217): the four example POMs call the broker at `https://127.0.0.1:8443`, the default HTTPS address; the certificate of the broker is trusted through `CONTRACTBROKER_CA_CERTIFICATE` (plugin setting of REQ-154) or the JDK trust store; the example README gives the steps. A test reads the example POMs and finds no `http://` broker address.
- Container build context (REQ-177): the splash picture, the changelog and each release's notes reach the image build (`.dockerignore` and `Dockerfile`); a test reads both files.
