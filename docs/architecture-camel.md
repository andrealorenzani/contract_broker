# Architecture: standalone Camel 4 and Camel XML routes (0.6.0)

Business rules: [Apache Camel](business-camel.md) (REQ-127 to REQ-130). The Spring Boot Camel 4 models are in [libraries](architecture-libraries.md).

## Which projects the plugin accepts (REQ-017, REQ-130)

The check runs in the Maven plugin before the analysis, on the project's artefacts:

| Spring Boot 3.x or later | Camel 4 (`org.apache.camel:camel-api` 4.x) | Camel 3 (`camel-api` 3.x) | Result |
|---|---|---|---|
| yes | any | no | accepted (as before) |
| yes | any | yes, no Camel 4 | refused: Camel 3 is not supported |
| no | yes | no | accepted: standalone Camel 4 |
| no | no | no | refused: neither Spring Boot 3.x nor Apache Camel 4 |
| older than 3 | no | no | refused: Spring Boot version not supported (message as before) |

- Camel 3 on the classpath with no Camel 4 is refused, even in a Spring Boot 3 project, because its routes would be read as nothing and no call would be reported (decision; a Spring Boot 3 project with Camel 3 that built before now stops with the message).
- The version comes from the `camel-api` artefact (assumption: the artefact exists in Camel 3 and 4; the fixtures check it).

## Standalone Camel 4 (REQ-127)

- The analysis is class-wide: `to`, `toD`, `ProducerTemplate` calls and the REST DSL are found in any class of the project, as in a Spring Boot project. No Spring context is started and no `RouteBuilder` base class is needed.
- Assumption to verify by a fixture without Spring: a `RouteBuilder` in a plain Java project gives the same calls and endpoints.
- Publish and verify goals and the rules of REQ-116 to REQ-119 apply unchanged.

## Camel routes in XML (REQ-128)

- Files: the `.xml` files of the compiled classes directory (`target/classes`, where the build copies `src/main/resources`).
- A file is a route file when it has an element in the Camel namespace `http://camel.apache.org/schema/spring` named `route`, `routes`, `routeContext`, `camelContext`, `rest` or `rests`, at any depth. Spring `beans` files with a `camelContext` inside are route files.
- Parsing: the JDK DOM parser, namespace aware, hardened: DOCTYPE declarations refused, external entities and XInclude off, entity expansion limited by the parser, file size at most 1 MiB (proposal). A file that fails to parse gives a warning and no calls (no guess).
- `to` and `toD` with a `uri` attribute: resolved as the Java DSL URIs, `{{key}}` placeholders from `application*.properties` and `application*.yml` (the same resolver). A URI with a runtime part is unresolved (REQ-028).
- `rest` with `get`, `post`, `put`, `patch`, `delete`, `head` children: path, `param` elements (`name`, `type` path, query, header or body, `required`, `dataType`), `outType`, `type`, `consumes`, `produces`. The result is the same operation records the Java REST DSL produces, so the OpenAPI document and the client definition code do not change.
- Response fields are recorded where the code gives a response type (REQ-181, ADR-220).

## Provider of an XML route (REQ-129)

- A class links an XML file when:
  1. an `@ImportResource` annotation of the class names the file in its `locations` or `value` (ASM annotation values), or
  2. a string constant of the class is the file's resource path, with an optional `classpath:`, `classpath*:` or `file:` prefix, and the class uses a type of the `org/apache/camel/` package.
- The provider is the nearest `@ContractProvider` on that class, or on the enclosing or loading classes, as for Java routes (REQ-014, REQ-119). `@ContractServiceName` works unchanged.
- A file linked by no class has no provider and falls under the strict default for an undeclared provider.
- No new annotation and no configuration key (decision, business).

## Decisions (0.6.0)

- Acceptance table above; Camel 3 refused when Camel 4 is absent (ADR-159).
- XML files found in the classes directory, recognised by Camel elements, hardened DOM parser, the Java models' records reused (ADR-160).
- Provider link by `@ImportResource` or by a constant path with a Camel type in the class (ADR-161).

## Limits

- Files loaded from other modules or jars are not read (assumption, as in the business text).
- Routes built from a runtime path, and loading classes not found, are unresolved or undeclared, not guessed.
- Camel 3 with Spring Boot is refused (1.0.1, REQ-162).

## 1.0.1 (planned): YAML, Camel 3 and camel-ahc

Business rules: [REQ-161 to REQ-163](business-camel.md). Decisions ADR-194 to ADR-196.

- YAML routes (REQ-161, ADR-194): YAML files of the main sources and resources whose root is a sequence with a `route`, `rest` or `from` entry. Read as a Jackson YAML tree, never bound to classes; files over 1 MiB are skipped with a finding. `to`, `toD` and `rest` are recorded as REQ-128 records XML routes; the provider of REQ-129 is the class that loads the file.
- Camel version (REQ-162, ADR-195): read from `META-INF/maven/org.apache.camel/camel-api/pom.properties` (or the jar name) on the compile classpath. Camel 3 standalone (Java DSL, XML, YAML) runs the same detectors and the same checks as Camel 4. Camel 3 with Spring Boot stops the build with a message.
- camel-ahc (REQ-163, ADR-196): `ahc:` and `ahc:http(s)://` producers in `to`, `toD` and `ProducerTemplate` calls are outgoing calls with library `camel-ahc`, with the response rule of REQ-181.
- Tests: fixtures with Camel 3.22.4 jars (test scope) and YAML routes; the Camel 4 fixtures give the same results.

## Response types of the HTTP libraries (1.1.0)

- Apache HttpClient 5 (REQ-120), `camel-http` (REQ-117) and `camel-ahc` (REQ-163) record the response type and fields of each call, as the other libraries do, so a removed response field fails `verify` for each of them (REQ-181, ADR-220). Models: `HttpClient5Model`, `CamelModel`, `ClientTypes` in `java/contract-analysis`.
