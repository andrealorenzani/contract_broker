# Code: standalone Camel 4 and Camel XML routes (0.6.0)

Design: [architecture-camel](architecture-camel.md). Requirements: REQ-017, REQ-127 to REQ-130.

## Which projects are accepted

`AbstractContractMojo.requireSupportedProject()` runs before the analysis and reads the artefacts of the Maven project:

1. `org.apache.camel:camel-api` present: major 4 or later is accepted, anything older is refused (`Apache Camel 3.x is not supported: only Camel 4 is.`), even with Spring Boot 3.
2. No Camel: `org.springframework.boot:spring-boot` absent gives `This project uses neither Spring Boot 3.x nor Apache Camel 4`; a major below 3 gives `Spring Boot X is not supported: only Spring Boot 3.x or later is.`

Standalone Camel 4 needs no change in the analysis: it is class-wide (`CamelModel`), and the Java DSL routes of a plain project give the same calls (`CamelStandaloneTest` compiles a `RouteBuilder` against the test classpath without any `spring` jar).

## XML routes

- `clients.XmlRoutes` is called by `ClientAnalyzer.analyse` after the bytecode analysis. Its calls and unresolved calls join the others (and are numbered with them); its REST operations go through `Engine.rest`, so `EndpointExtractor` and the client definition do not change.
- Files: every `*.xml` under the classes directory (`ProjectClasses.directory()`). A file is read only when its first 64 KiB hold the Camel namespace `http://camel.apache.org/schema/spring` and it has a `route`, `routes`, `routeContext`, `camelContext`, `rest` or `rests` element in that namespace. Other XML files are ignored without a warning.
- Parser: SAX, namespace aware, `disallow-doctype-decl`, external entities and DTD loading off, secure processing, no XInclude; the SAX events build a small tree (`XmlRoutes.Node`) that keeps the line of each element. A file over 1 MiB is skipped with `skipped, too large: <file>` (only when it is a Camel file); a DOCTYPE or a syntax error gives `cannot read the Camel routes of <file>: ...`. Both are warnings, never calls.
- Calls: `to`, `toD` and `wireTap` with a `uri` attribute. The URI is read by `CamelModel.read` (shared with the Java model: placeholders `{{key}}`, simple-language variables, endpoint options removed, `httpMethod=`), then `UrlResolver.resolve`. Per `route`: `setHeader CamelHttpMethod` with a `constant` or `simple` child sets the method (a computed one is unresolved), `CamelHttpUri/Path/Query` make later calls unresolved, other non-`Camel` header names are recorded (names only), `setBody`, `transform` and `marshal` make the call a `POST` with an empty body schema. A `to` inside a `rest` verb is a call too.
- Location of a call: class name = the resource path (`camel/routes.xml`), method = the route `id` or the element name, line = the line of the element.
- REST: `rest` (`path` or `uri`, `consumes`, `produces`) with `get`, `post`, `put`, `delete`, `patch`, `head` children (`path`/`uri`, `type`, `outType` as class names, `consumes`, `produces`, `param` with `name`, `type`, `dataType`, `required`) give `RestOperation` records like the Java REST DSL; `Foo[]` is an array.

## Provider of an XML file

A class loads a file when its `@ImportResource` (`value` or `locations`) names it, or when one of its string constants (field constants or `ldc`) is the file's path (prefixes `classpath:`, `classpath*:`, `file:` and a leading `/` ignored) and the class uses a type of `org/apache/camel/`. Among the loading classes, sorted by name, the first with `@ContractProvider` on itself or on an enclosing class (`Outer$Inner` then `Outer`) names the provider, with its `external` flag and severity. A file with no such class has no provider: the strict default of an undeclared provider applies. No annotation or option was added. `@ContractServiceName` is read as before.

## Tests

| Requirement | Tests |
|---|---|
| REQ-017, REQ-130 | `ConfigurationTest` (`onlySpringBoot3OrLaterIsAccepted`, `aCamelProjectNeedsCamel4OrSpringBoot3`, `standaloneCamel4IsAcceptedAndCamel3IsRefused`) |
| REQ-127 | `CamelStandaloneTest`, `ConfigurationTest.standaloneCamel4IsAcceptedAndCamel3IsRefused` |
| REQ-128 | `CamelXmlTest` (calls, unresolved, REST, DOCTYPE and broken files, oversize file) |
| REQ-129 | `CamelXmlProviderTest` (loading class and nearest provider, alias, unlinked file) |
