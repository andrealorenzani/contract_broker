# Architecture: Gradle plugin and Kotlin (1.0.1)

Business rules: [build tools, REQ-164 and REQ-165](business-build-tools.md); the rules applied are REQ-010 to REQ-024 (Gradle) and REQ-012 to REQ-014 (Kotlin). Decisions ADR-197 to ADR-200. The Maven plugin's modules are in [plugin](architecture-plugin.md).

## Modules (in `java/`, built by Maven)

| Module | Packaging | Role |
|---|---|---|
| `contract-runner` | jar | the publish and verify flows, the broker-URL rule and the configuration checks, with plain inputs (class directories, classpath files, settings); moved out of the Maven plugin, used by both plugins (ADR-198) |
| `contract-gradle-plugin` | jar (shaded) | the Gradle plugin: id `name.andrealorenzani.contractbroker`, extension `contractBroker`, tasks `contractBrokerPublish` and `contractBrokerVerify`; `gradle-api` is compile-only |
| `contract-gradle-marker` | pom | the plugin marker `name.andrealorenzani.contractbroker.gradle.plugin` that `plugins { id(...) }` resolves; points to the plugin artefact |

Dependencies: the Gradle plugin to runner, analysis, broker-client and core; the runner to analysis, broker-client and core; the Maven plugin to the runner. The marker has no code.

## Gradle (REQ-164)

- Settings: the same as the Maven plugin (broker URL, service name, environment, check modes, external Swagger files, branch and publication switch, `caCertificate` as one or more paths separated by commas, ADR-191) in the extension. Groovy and Kotlin build scripts use the same `Property` types.
- Inputs of a task: the main class directories (`sourceSets.main.output.classesDirs`) and the compile classpath, as `@InputFiles`; the version is `project.version`.
- Token: read in the task action from `CONTRACTBROKER_TOKEN` or the property `contractbroker.token`. It is never a task input, so the configuration cache does not store it (ADR-199).
- Configuration cache: compatible; the tests run the build twice with `--configuration-cache` and check that no token is written under `.gradle`.
- Publication happens only on the configured branch (default `main`) or with the switch on, as with Maven.
- Gradle versions: the plugin is compiled against `gradle-api` 8.11.1 (latest on Maven Central through `dev.gradleplugins`, Apache-2.0); the tests run on that TestKit version and on one Gradle 9 distribution at build (assumption on the minimum version: 8.5).
- Distribution: Maven Central (the same publish path as the Maven artefacts). Gradle Plugin Portal: not used (owner decision, ADR-197).

## Kotlin (REQ-165)

- Kotlin is analysed from compiled classes (`build/classes/kotlin/main` under Gradle, `target/classes` under Maven): the bytecode reader of [plugin](architecture-plugin.md) is unchanged.
- `kotlinx-metadata-jvm` 0.9.0 (Apache-2.0) reads the `@kotlin.Metadata` annotation of each class: it gives the return type of `suspend` functions (the bytecode return type is `Object`) and the nullability of properties used for DTO schemas. Kotlin sources are not read.
- A class without Kotlin metadata is read as a Java class.

## Tests

- Gradle TestKit fixtures with Groovy and with Kotlin build scripts; publish and verify against a local HTTP stub of the broker; the same findings as the Maven fixture of the same project. Two Gradle legs, none skipped: 9.8.2 on the default JDK; 8.11.1 on the default JDK, or on JDK 21 (`CONTRACTBROKER_TEST_JDK21_HOME`) when the default JDK is 24 or later (ADR-238).
- Configuration-cache run twice; no token in `.gradle` files.
- Kotlin fixture: a `suspend` controller returns a typed body; a data class DTO gives the same schema as the Java DTO; a companion `const val` path is resolved.
- The shared runner keeps the Maven plugin tests as the regression.

## Limits

- The Gradle plugin has no Kotlin DSL-specific API beyond the extension (the Kotlin accessors come from the extension type).
- Kotlin nullability and suspend types depend on the Kotlin metadata version; the fixture uses Kotlin 2.x.
- The `caCertificate` list is comma-separated: a path with a comma is not supported.
