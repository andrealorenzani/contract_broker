# Architecture: Maven plugin

The plugin lives in `java/`, a multi-module Maven build (groupId `name.andrealorenzani.contractbroker`). It is written for Java 17 bytecode (`maven.compiler.release` 17) and runs on any JDK 17 or later. Analysed projects must be Spring Boot 3.x or later (REQ-017).

## Modules

| Module | Packaging | Role |
|---|---|---|
| `contract-annotations` | jar | the `@ContractProvider` annotation (`value`, `external`), no dependency; analysed projects depend on it (REQ-014, ADR-035) |
| `contract-core` | jar | the contract model (client definition, findings, check modes), the breaking-change rules (REQ-025), the OpenAPI reading (JSON and YAML), the Swagger 2.0 conversion to OpenAPI 3.x, the OpenAPI comparison; no Maven and no bytecode |
| `contract-analysis` | jar | reads bytecode (ASM) and configuration; builds the client definition (REQ-012 to REQ-014, REQ-028) and the OpenAPI endpoint definition (REQ-011) |
| `contract-broker-client` | jar | HTTP client of the broker API (JDK `java.net.http` and Jackson): publish, resolve, consumers, external Swagger, verification results |
| `contract-maven-plugin` | maven-plugin | the two goals and the POM configuration (REQ-015, REQ-016); only wiring and Maven logging |

Dependencies go one way: plugin to broker-client, analysis and core; analysis to core and annotations; broker-client to core. The core and the annotations module have no dependency on the others. The contract-analysis test fixtures are compiled from its source folder by build-helper; no test jar is built or deployed (ADR-040).

## Analysis approach (bytecode, static)

- **Input**: the directory `target/classes` and the jars and directories of the compile classpath (from `MavenProject`). Bytes are read with ASM `ClassReader`; no `ClassLoader` loads project classes, so no static initialiser runs (REQ-027, security).
- **Endpoints (REQ-011)**: classes with `@RestController` or `@Controller`; methods with `@RequestMapping` and its shortcuts; parameter annotations `@PathVariable`, `@RequestParam`, `@RequestHeader`, `@RequestBody`; return types read from the generic signature. Schemas come from the fields or record components of the DTO classes (Jackson names from `@JsonProperty`, `@JsonAlias` ignored). The result is an OpenAPI 3.0.3 document built with `swagger-models`.
- **Outgoing calls (REQ-012, REQ-013)**: one detector per library:
  - RestTemplate: `getForObject`, `getForEntity`, `postForEntity`, `exchange` and the other methods; the URL argument and the response class.
  - RestClient: the `get()/post()/...` chain, `uri(...)`, `retrieve().body(Class)`.
  - WebClient: the same chain, `retrieve().bodyToMono(Class)` and `bodyToFlux`.
  - OkHttp: `Request.Builder().url(...)` and `newCall(...)`; the response body type is not known statically (fields not recorded, reported as a limitation of the call).
  - OpenFeign: interfaces annotated `@FeignClient` with mapping annotations on their methods.
  - Spring `@HttpExchange`: interfaces with `@GetExchange` and the other exchange annotations; the base URL comes from the bean that builds the proxy.
  - Camel 4 routes and REST DSL, Apache HttpClient 5 (classic API) and Retrofit interfaces (0.5.0): see [libraries](architecture-libraries.md).
- **Constant values**: a small symbolic evaluator per method tracks string constants (`ldc`, `static final` fields, `@Value("${key}")` fields, `@ConfigurationProperties` fields) and the builder chain of the clients. It follows calls to private helper methods of the project up to a fixed depth (3). Anything else is unknown.
- **Configuration (REQ-012)**: `application.properties`, `application.yml` and `application-<profile>.*` in `target/classes`, read with `java.util.Properties` and Jackson YAML (no object construction). Placeholders `${key:default}` are resolved; a key missing in all files is unknown.
- **Provider naming (REQ-014)**: `@ContractProvider("name")` on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` method that builds the client. The nearest annotation wins: method, then interface or class, then the bean. An unnamed call is reported as unannotated (REQ-024).
- **Unresolved (REQ-028)**: a URL, a method or a parameter that is not a constant, a reflective call, or a computed target. Each is written into the client definition as an `unresolved` entry with the location (class, method, line from the `LineNumberTable`).

## Client definition (wire format, `schemaVersion` 1)

JSON object: `schemaVersion`, `service`, `version`, `calls[]`, `unresolved[]`. A call has `id`, `library`, `provider`, `providerSource` (`annotation`, `pom`, `external`), `method`, `path` (template), `pathParams`, `queryParams`, `headers`, `requestBody` (an OpenAPI schema object or null), `response` (an OpenAPI schema object, fields and types it reads), and `location`. Bodies and responses use OpenAPI schema objects, so the same comparison serves both directions.

## Publication goal (after the build, REQ-010, REQ-016)

- Bound to the `package` phase; runs only when the branch is the configured one (default `main`) or the switch is on.
- Branch detection: the property `contractbroker.branch` if set, else the branch named in `.git/HEAD` (plain file read, no Git library). If undetermined, the goal does not publish and logs a warning.
- Publishes the endpoint definition (`PUT .../endpoints`) and the client definition (`PUT .../clients`) for the configured service and the project version.
- Then uploads each file of `externalSwaggers` (`PUT .../external/{provider}/swagger`) for the configured service and the project version. Each file is read by `contract-core` (JSON or YAML; a Swagger 2.0 file is converted to OpenAPI 3.x and the conversion warnings are logged) and sent as OpenAPI 3.x JSON. A file that cannot be read or converted, or is over 10 MiB, fails the goal and is not uploaded (strict default).
- Version: the Maven project version as it is, `-SNAPSHOT` included (REQ-032). A rebuilt snapshot replaces its definitions (last publish wins).

## External API files (REQ-009, REQ-019)

- Accepted formats: OpenAPI 3.0 and 3.1, and Swagger 2.0; JSON or YAML, decided by the content, not the extension. Read with the swagger-parser reader and the safe Jackson YAML parser (no object construction).
- Swagger 2.0 is converted to OpenAPI 3.x in `contract-core` (ADR-030) before the upload; the broker stores only OpenAPI 3.x. The conversion may change types (examples, to verify on fixtures: `file` becomes a binary string, `collectionFormat` becomes a parameter style) and names (`#/definitions/` references become `#/components/schemas/`). The warnings are logged and the documentation tells users so (REQ-009).
- Per consumer: a file is stored for the consuming service, version and provider (ADR-031). The verification goal reads the file declared in the POM first (ADR-034); only without a declared file does it read the stored one back with `GET .../external/{provider}/swagger` (REQ-019).

## Verification goal (test time, REQ-018 to REQ-024, REQ-026)

- Bound to the `test` phase, after surefire. It does not need the publish goal to have run: it generates the endpoint definition of this build in memory.
- Steps: (1) analyse the build; (2) for each external provider called that has a file declared in `externalSwaggers`, read and convert the file in the project, before any call to the broker (ADR-034); (3) for each other provider called, resolve its endpoint definition in the environment (`GET .../endpoints/resolve`), and for an external provider without a declared file use the external Swagger of this service and version (`GET .../external/{provider}/swagger`); (4) validate the calls against them with the rules of `contract-core`; (5) fetch the consumers of this service in the environment (`GET .../consumers`) and check each consumer call against this build's endpoint definition; (6) report the findings to the broker (`POST .../verifications`) and to the Maven log; (7) apply the modes.
- Declared file rules (ADR-034): the POM file wins over the broker's stored file; a declared file that cannot be read, converted or is over 10 MiB is not replaced by the stored one (no fallback): each call to that provider gets a `brokenContract` finding, and its mode applies. The check runs without the broker too, so a declared file is validated even when the broker cannot be reached. Only files of providers the build calls are read; a declared file for a provider no call targets is not read by verify (publish still uploads it).
- Modes (REQ-024), one per check: broken contract, unannotated call, unresolved call, unreachable broker; each `fail`, `warn` or `ignore`. Default `fail`. The `undeclaredProvider` option is retired at 1.2.0: it is ignored with a warning, and a provider without a declared file is external (REQ-188).
- Findings name the call, the consumer, the provider and the counterpart version used (`deployed`, `latest` or `POM file` for a declared file, REQ-022).

## Breaking-change rules (REQ-025), in `contract-core`

Breaking: a path, method, parameter or header used by a consumer is removed or renamed; a required parameter or header is added; the type of a parameter, or of a request or response field the consumer reads, changes; a response field the consumer reads is removed. Not breaking: optional parameters, headers or response fields added; endpoints added. Path template parameters are compared by position, so a renamed template variable with the same position is not breaking (decision below).

## Configuration in the POM (REQ-015)

From 0.4.0 the verify and publish phases first call the registration route, so a new service is registered to the token team (ADR-112, [teams](architecture-teams.md)). Properties in the plugin `<configuration>`: broker URL, service name, environment, the five check modes, the branch, the publication switch and the external API files (`externalSwaggers`: provider name to file path, REQ-009). The team token is never in the POM: it is read from the environment variable `CONTRACTBROKER_TOKEN` by default, or from the property `contractbroker.token` (REQ-015). From 0.6.1 the broker URL must start with `https://`; `http://` is accepted only to `127.0.0.1` (ADR-175), with one build-log line that the token travels without encryption on this machine; any other `http://` URL stops the build with the rule's message. The property `contractbroker.allowInsecureHttp` is ignored (a value only logs a warning). The local certificate is trusted through `caCertificate` (REQ-105, [localhost](architecture-localhost.md)).

## Decisions

- **Bytecode analysis with ASM**: the build output is the input, as required by "analyses the built project"; it sees the types after compilation and does not need sources of dependencies. Alternatives: source analysis (Spoon, JavaParser: needs sources, weaker type information for dependencies), a Spring context at run time (refused by REQ-027), an annotation processor (runs inside the user's compiler, not after the build, and sees only the compiled unit).
- **No class loading** of the analysed project: ASM only. Safe against static initialisers and against code execution from the analysed project.
- **Symbolic evaluation limited to one method and three helper levels**: keeps the analysis predictable; anything beyond is reported as unresolved, not guessed (REQ-028).
- **Java HTTP client from the JDK**: no HTTP library dependency; TLS and proxies come from the JDK; the JDK trust store decides which broker certificates are trusted, so a broker certificate from an internal authority needs that authority in the trust store (the plugin property `caCertificate` takes the CA file, ADR-133).
- **Refuse plain HTTP except to `127.0.0.1`** (REQ-015, REQ-145; 0.6.1, ADR-175, replaces the 0.4.0 warning of ADR-112): the token never travels in clear to another machine; the build log notes once that it travels without encryption on this machine. The property `contractbroker.allowInsecureHttp` is ignored. The broker serves plain HTTP only on `127.0.0.1` (ADR-169; see [listeners](architecture-listeners.md)).
- **Path parameters compared by position** (see the breaking rules).
- **Spring Boot version read from the resolved `spring-boot` artefact** of the project's classpath, never by loading classes; major version 3 or later passes.
- **Maven goals bound to `package` and `test`**: the two moments of REQ-010 and REQ-018.
- **Swagger 2.0 converted in the plugin, before the upload** (ADR-030): the plugin is the only client that reads external files; no Rust Swagger 2.0 converter is in the shortlist. Alternatives: conversion in the broker (postponed, see future work), or manual conversion by each team (more work, same result).
- **External files uploaded by the publish goal from the POM** (ADR-033): the team declares its files with the other publication settings; a manual upload would leave them outside the build.
- **Declared external file wins in verify, no fallback** (ADR-034): the file of this build is the one that is true for this build, and it is checked before the broker is contacted, so the first build of a new version is validated too. A stored file is never used instead of an unusable declared file, because that would hide a broken build.
- **Publication version as it is** (REQ-032, ADR-032): the Maven version, `-SNAPSHOT` included, matches the build identity; last publish wins keeps repeated snapshot builds working.

## Service alias (0.2.0; REQ-053, REQ-054)

- `@ContractServiceName("name")` on the application class is read from `target/classes` with ASM (class annotation only). Zero or one per build; two is a build error. The annotation lives in `contract-annotations` (`CLASS` retention, `TYPE` target).
- The publish goal sends the alias before the clients (`PUT .../alias`, `null` when the class has no annotation). The verify goal is unchanged: the broker resolves a provider given by name or by alias.
- Detail and the broker rules: [aliases and map](architecture-map.md).

## Severity (0.3.0; REQ-068)

- `@ContractProvider` takes `severity` (`WARNING`, `HIGH` default, `CRITICAL`) in `contract-annotations`; the enum `Severity` is in the same jar, with no dependency.
- `contract-analysis` gives each call the severity of its nearest `@ContractProvider` (the nearest-wins rule of REQ-014); no annotation gives `HIGH`.
- `contract-core` writes `severity` in each call of the client definition; the field is optional (`schemaVersion` stays 1); a call without it counts as `HIGH`.
- Fixtures: one client with each severity, one without annotation; tests check the wire field.
- Details of the outage answer: [outages and severity](architecture-outage.md).

## Risks and limits (for the roadmap)

- Constant propagation is shallow: some real URL constructions will be reported as unresolved.
- Spring Boot 4 may use the Jackson 3 packages (assumption, to verify on a fixture); the detectors must then cover both annotation packages.
- Plugin dependencies (ASM, Jackson, swagger-models, the Swagger converter) may clash with Maven's own libraries; no shading in 0.0.1.
- A Swagger 2.0 conversion may change types or names of a file: the logged warnings say so, and only fixture tests check the conversion.

## 2.1.0: off unless enabled, in every plugin (REQ-218, ADR-265)

- Every contract plugin is off by default and has the same switch, `contractbroker.skip`, default `true` (ADR-265, owner's answer at the 2.1.0 REFINE):
  - Maven: `-Dcontractbroker.skip=false` or `<contractbroker.skip>false</contractbroker.skip>` in the POM properties. `AbstractContractMojo` returns at once while it is set. An explicit `<skip>false</skip>` of 2.0.x keeps working.
  - Gradle plugin: `-Pcontractbroker.skip=false` or `contractBroker { skip = false }`. `contractBrokerPublish` and `contractBrokerVerify` are reported as SKIPPED while it is set.
  - Flutter Gradle plugin: `-Pcontractbroker.skip=false` or `contractBrokerFlutter { skip = false }`. Its hooks on `test` and on the release build run only when not skipped and `contractbroker.automatic` (default `true`) is true.
  - The Dart command line `contract_broker_flutter` is a command run by hand or by CI, not a plugin: no switch.
- The example POMs (`example/consumer`, `example/producer`, `example/camel-*`) set the property in their own `<properties>`, so their commands run the checks as written. The example Flutter app has no Android build in the repository.
- A build that relied on the default publishes and checks nothing after 2.1.0 (one release-note item per plugin).

## 1.0.1: shared runner, trust files, Gradle

- The publish and verify flows move to `java/contract-runner` (ADR-198), used by this Maven plugin and by the Gradle plugin ([build tools](architecture-build-tools.md)). The Maven plugin keeps only the Maven wiring; its tests are the regression.
- `caCertificate` (REQ-154, ADR-191): one or more authority files separated by commas, all trusted through one trust store; without it the JDK trust store, as before.
- Camel 3 and YAML routes and camel-ahc: see [camel](architecture-camel.md). Kotlin: see [build tools](architecture-build-tools.md).
