# Usage: Maven plugin

The plugin and the annotations library are added to a Spring Boot 3.x or later project. Two goals run in the build:

- `verify`, in the `test` phase, checks the project's contracts against the broker, in both directions;
- `publish`, in the `package` phase, sends the contracts to the broker, from the `main` branch by default.

Both goals need the broker. `publish` also needs the team token; `verify` needs none for a broker that allows reads.

Since 2.1.0 the plugin is off by default: a build runs neither goal until it sets `contractbroker.skip` to `false` (`-Dcontractbroker.skip=false`, or `<contractbroker.skip>false</contractbroker.skip>` in the POM properties). A build that relied on the 2.0.x default checks nothing until it does; this is a breaking change.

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
    <brokerUrl>https://127.0.0.1:8080</brokerUrl>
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

- `brokerUrl` is the address of the broker (required). It must start with `https://`. The one exception is plain `http://127.0.0.1` (this machine), where the build log says once that the token travels without encryption on this machine; any other plain `http://` URL, including `http://localhost`, stops the build with a message that names the rule. The property `contractbroker.allowInsecureHttp` is removed: when it is set, the build warns that it has no effect.
- `environment` is required by `verify`: the name of the environment the contracts describe, such as `test`.
- The service name is the artifact id, unless `serviceName` says otherwise. The first `verify` or `publish` registers the service to the team of the token.
- The other settings are the checks (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `unreachableBroker`: `fail`, `warn` or `ignore`, `fail` by default), `publishBranch` (`main` by default), `externalSwaggers`, `externalSwaggerDirectory` (a folder inside the project with one definition file per provider, named after it; a file declared in `externalSwaggers` wins), `timeoutSeconds` and `skip` (`true` by default since 2.1.0: `false` runs the goals). The `undeclaredProvider` setting is retired: a build that sets it gets a warning and the setting is ignored. All settings are in [plugin settings](code-plugin.md#using-the-plugin).

## Token

The token is read from `-Dcontractbroker.token`, from a property of the Maven settings, or from the environment variable `CONTRACTBROKER_TOKEN`. A token written in a POM stops the build. `publish` fails without a token; `verify` runs and warns that the results are not sent.

## HTTPS and the CA file

The `brokerUrl` must start with `https://`. A plain `http://` URL is accepted only for `127.0.0.1` (the loopback exception: the build log says once that the token is sent in clear on this machine); any other plain `http://` URL stops the build with a message that names the rule. The former property `contractbroker.allowInsecureHttp` has no effect any more: when set, the build warns.

For a broker that serves HTTPS with a certificate the JDK does not know, such as the server certificate of [the certificate command](usage-broker.md#the-certificate-command), set `caCertificate` (or `CONTRACTBROKER_CA_CERTIFICATE`) to the PEM or DER file of its authority (`ca.crt` for that command), not to the server certificate. The file is trusted besides the JDK authorities, and the path is relative to the project. Without it the build fails with `unreachable_broker ... PKIX path building failed`.

```xml
<configuration>
  <brokerUrl>https://127.0.0.1:8080</brokerUrl>
  <caCertificate>/path/to/contract_broker/local-tls/ca.crt</caCertificate>
  <environment>test</environment>
</configuration>
```

## Goals that are skipped

Each switch below stops a goal or a finding. Keep the goals running by not setting them in the build; the last row explains how to check the log.

| Switch | Effect | How to avoid it |
|---|---|---|
| `contractbroker.skip` is `true`, the default since 2.1.0 (`-Dcontractbroker.skip=true` or `<skip>true</skip>`) | both goals do nothing | set it to `false` in a build that should check the contracts; the examples do it in their own properties |
| packaging `pom` | both goals do nothing (a project without code) | use a packaging that has code |
| `-Dcontractbroker.publish=false` | `publish` does nothing: "Publication is switched off." | remove the switch |
| a branch other than `contractbroker.publishBranch` (default `main`) | `publish` does nothing; with no readable branch (detached HEAD) it warns | build on the `main` branch, or force it with `-Dcontractbroker.branch=main` |
| a check set to `warn` or `ignore` (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `unreachableBroker`) | the finding no longer fails the build | keep the default `fail` |
| the lifecycle | `mvn test` runs `verify` only; `mvn package` and `mvn install` run both; `-DskipTests` and `-Dmaven.test.skip` do not skip either goal; a lifecycle that stops before `test` runs neither | run `mvn install` and look for both goals in the build log |

There is no offline mode: a goal that needs the broker and cannot reach it fails, unless `unreachableBroker` is `warn` or `ignore`.

## Expected data and standard annotations

A consumer may leave out optional data, but must send every mandatory item of the provider; the provider may drop the data that no consumer reads or expects. Data is EXPECTED when it carries `@ContractExpected` (library `contract-annotations`) or a standard not-null annotation: `jakarta` or `javax` `validation.constraints` `NotNull`, `NotBlank` or `NotEmpty`, `org.jetbrains.annotations.NotNull`, `org.springframework.lang.NonNull` or `javax.annotation.Nonnull`. The standard annotations count on both sides, and on the input they also make the item mandatory. The full rules are in [decoration](usage-decoration.md#standard-annotations).

## Running the build

From the project directory, with the token exported (see [first steps](usage-configuration.md#first-steps)):

```sh
mvn install
```


## Gradle

The Gradle plugin checks Spring Boot 3.x projects built with Gradle (REQ-164), in a Groovy or a Kotlin build script. Its checks and rules are those of the Maven plugin; its settings are below. It needs the Java plugin, which the Kotlin and Spring Boot plugins apply.

The plugin is published to Maven Central only. Resolve it from there in `settings.gradle` (or `settings.gradle.kts`), or from the Maven repository folder of the release zip:

```groovy
pluginManagement {
  repositories {
    mavenCentral()
  }
}
```

Apply the plugin and set the settings in `build.gradle`:

```groovy
plugins {
  id 'java'
  id 'name.andrealorenzani.contractbroker' version '<version>'
}

contractBroker {
  brokerUrl = 'https://127.0.0.1:8080'
  environment = 'test'
  caCertificate = '/path/to/contract_broker/local-tls/ca.crt'
}
```

The same in `build.gradle.kts`, with the Kotlin DSL:

```kotlin
plugins {
  java
  id("name.andrealorenzani.contractbroker") version "<version>"
}

contractBroker {
  brokerUrl.set("https://127.0.0.1:8080")
  environment.set("test")
  caCertificate.set("/path/to/contract_broker/local-tls/ca.crt")
}
```

`<version>` is the version of the release you use. Kotlin classes are read from `build/classes/kotlin/main`, as in the Maven plugin.

### Tasks

| Task | What it does |
|---|---|
| `contractBrokerPublish` | publishes the project's contracts to the broker |
| `contractBrokerVerify` | checks the project's contracts against the broker |

Both are in the group `verification`. They are registered only when the Java plugin is applied. They are not part of `check` or `build`, so run them by name:

```sh
./gradlew contractBrokerVerify
./gradlew contractBrokerPublish
```

The tasks read the classes of the main source set, its compile classpath and the project version. The Gradle plugin has the `skip` setting of the Maven plugin: `contractBroker { skip = false }` or `-Pcontractbroker.skip=false`. It is `true` by default since 2.1.0, so the tasks do nothing until the build sets it to `false`; the Flutter Gradle plugin has the same switch.

### Settings

The `contractBroker` block sets the extension. Each setting can also come from a Gradle property (`-P`, or the user's `gradle.properties`) with the prefix `contractbroker.`:

| Setting | Gradle property | Default |
|---|---|---|
| `brokerUrl` | `contractbroker.url` | none; the URL rules of the Maven plugin apply (the shared runner) |
| `serviceName` | `contractbroker.serviceName` | the project name |
| `environment` | `contractbroker.environment` | none |
| `brokenContract`, `unannotatedCall`, `unresolvedCall`, `unreachableBroker` | `contractbroker.` and the same name | `fail` (`fail`, `warn` or `ignore`) |
| `publishBranch` | `contractbroker.publishBranch` | `main` |
| `publish` | `contractbroker.publish` | `true`; `false` switches publication off |
| `skip` | `contractbroker.skip` | `true` since 2.1.0; `false` runs the tasks |
| `branch` | `contractbroker.branch` | the branch read from `.git/HEAD` |
| `externalProviders` | none (block only) | empty |
| `externalSwaggers` | none (block only): provider name to file path | empty |
| `externalSwaggerDirectory` | `contractbroker.externalSwaggerDirectory` | none; a folder inside the project with one `.json`, `.yaml` or `.yml` file per provider, named after it | empty |
| `timeoutSeconds` | `contractbroker.timeoutSeconds` | 30 |
| `caCertificate` | `contractbroker.caCertificate` | none; PEM or DER files separated by commas, trusted besides the JDK's authorities |

Publication happens only on `publishBranch`, as with Maven.

### Token

The token comes from the Gradle property `contractbroker.token` (`-Pcontractbroker.token=...` or the user's `gradle.properties`) or from the environment variable `CONTRACTBROKER_TOKEN`. The build refuses a token written in the `gradle.properties` of the project or of the root project. The token is read when the task runs and is never a task input, so the configuration cache does not store it. The tasks are compatible with the configuration cache.

### Gradle versions and limits

The plugin is tested on Gradle 8.11.1 and on Gradle 9. Older versions are not tested; the minimum version is an assumption.
