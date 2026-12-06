# Usage: Maven plugin

The plugin and the annotations library are added to a Spring Boot 3.x or later project. Two goals run in the build:

- `verify`, in the `test` phase, checks the project's contracts against the broker, in both directions;
- `publish`, in the `package` phase, sends the contracts to the broker, from the `main` branch by default.

Both goals need the broker. `publish` also needs the team token; `verify` needs none for a broker that allows reads.

## Dependencies and plugin

Install the libraries of this repository once, as in the [README](../README.md#installation): `mvn -f java/pom.xml install -DskipTests`. Then add them to the POM of the project (use the version of the release you build):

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

- `brokerUrl` is the address of the broker (required). Plain HTTP to a loopback address gives no warning; plain HTTP to another machine gives a warning in the build log, because the token travels without encryption.
- `environment` is required by `verify`: the name of the environment the contracts describe, such as `test`.
- The service name is the artifact id, unless `serviceName` says otherwise. The first `verify` or `publish` registers the service to the team of the token.
- The other settings are the checks (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `undeclaredProvider`, `unreachableBroker`: `fail`, `warn` or `ignore`, `fail` by default), `publishBranch` (`main` by default), `externalSwaggers`, `timeoutSeconds` and `skip`. All settings are in [plugin settings](code-plugin.md#using-the-plugin).

## Token

The token is read from `-Dcontractbroker.token`, from a property of the Maven settings, or from the environment variable `CONTRACTBROKER_TOKEN`. A token written in a POM stops the build. `publish` fails without a token; `verify` runs and warns that the results are not sent.

## HTTPS and the CA file

For a broker that serves HTTPS with a certificate the JDK does not know, such as the self-signed certificate of [HTTPS on localhost](usage-broker.md#https-on-localhost), set `caCertificate` (or `CONTRACTBROKER_CA_CERTIFICATE`) to the PEM or DER file of the certificate or of its authority. The file is trusted besides the JDK authorities, and the path is relative to the project. Without it the build fails with `unreachable_broker ... PKIX path building failed`.

```xml
<configuration>
  <brokerUrl>https://localhost:8443</brokerUrl>
  <caCertificate>/home/you/contract-broker-tls/tls.crt</caCertificate>
  <environment>test</environment>
</configuration>
```

## Goals that are skipped

Each switch below stops a goal or a finding. Keep the goals running by not setting them in the build; the last row explains how to check the log.

| Switch | Effect | How to avoid it |
|---|---|---|
| `-Dcontractbroker.skip=true` (or `<skip>true</skip>`) | both goals do nothing | do not set it in a build that should check the contracts; the examples use it only for a build without a broker |
| packaging `pom` | both goals do nothing (a project without code) | use a packaging that has code |
| `-Dcontractbroker.publish=false` | `publish` does nothing: "Publication is switched off." | remove the switch |
| a branch other than `contractbroker.publishBranch` (default `main`) | `publish` does nothing; with no readable branch (detached HEAD) it warns | build on the `main` branch, or force it with `-Dcontractbroker.branch=main` |
| a check set to `warn` or `ignore` (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `undeclaredProvider`, `unreachableBroker`) | the finding no longer fails the build | keep the default `fail` |
| the lifecycle | `mvn test` runs `verify` only; `mvn package` and `mvn install` run both; `-DskipTests` and `-Dmaven.test.skip` do not skip either goal; a lifecycle that stops before `test` runs neither | run `mvn install` and look for both goals in the build log |

There is no offline mode: a goal that needs the broker and cannot reach it fails, unless `unreachableBroker` is `warn` or `ignore`.

## Running the build

From the project directory, with the token exported (see [first steps](usage-configuration.md#first-steps)):

```sh
mvn install
```

