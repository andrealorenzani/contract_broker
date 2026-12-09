# Business: Apache Camel and more HTTP libraries (0.5.0)

Teams that build integrations with Apache Camel call REST services from routes and expose REST endpoints through the Camel REST DSL. They want the same build-time contract checks as Spring Boot services. Apache HttpClient 5 and Retrofit are two other major Java HTTP libraries, common in Spring Boot services and not yet read by the plugin; they are added in the same version.

## Users

- **Apache Camel teams**: Camel 4 routes on Spring Boot 3.x or later, in Java DSL.
- **Teams using Apache HttpClient 5 or Retrofit** in Spring Boot 3.x or later services.

## Requirements

- REQ-116 (implemented): The plugin analyses Apache Camel 4 projects that run on Spring Boot 3.x or later through `camel-spring-boot-starter`, with routes written in the Java DSL (`RouteBuilder`). The same two goals, publish and verify, and the same checks apply as for Spring Boot projects.
- REQ-117 (implemented): Each HTTP or HTTPS endpoint of `camel-http` that a route calls (`to` and `toD` with a readable URI, and `ProducerTemplate` calls with a readable URI) is an outgoing call with its target provider, method, path, query parameters, headers and request body, as REQ-013 records them, and the response fields and types where the code gives a response type (REQ-181). A URI built only at runtime is unresolved (REQ-028).
- REQ-118 (implemented): The endpoints of the Camel REST DSL (`rest()` with its verbs, paths, path and query parameters, and its consumed and produced types) form the endpoint definition of the service, an OpenAPI document generated statically as REQ-011 requires.
- REQ-119 (implemented): `@ContractProvider("name")` decorates Camel calls in the same way as REQ-014: on a `RouteBuilder` class, on a method that builds an endpoint or a route, or on the `@Bean` that builds the Camel HTTP component or the `ProducerTemplate`. The nearest one wins. `@ContractServiceName` works unchanged.
- REQ-120 (implemented): The plugin analyses calls made with Apache HttpClient 5 through its classic API (`CloseableHttpClient` with `HttpGet`, `HttpPost` and the other request classes, or `ClassicRequestBuilder`), and records each call as REQ-013 requires, and the response fields and types where the code gives a response type (REQ-181). The provider is named as in REQ-014.
- REQ-121 (implemented): The plugin analyses Retrofit interfaces: methods annotated `@GET`, `@POST`, `@PUT`, `@PATCH`, `@DELETE`, `@HEAD` or `@HTTP`, with `@Path`, `@Query`, `@Header` and `@Body`, recorded as REQ-013 requires. The provider is named with `@ContractProvider` on the interface or on the `@Bean` that builds the Retrofit client (REQ-014).
- REQ-122 (implemented): The `example/` folder holds a Camel producer and consumer for the same booking case as the Spring Boot example (REQ-061). Its POMs publish and verify it as the Spring Boot example does (REQ-080).

## Decisions

- Camel is read only through the Spring Boot starter (MINOR): the plugin reads Spring Boot projects only (REQ-017), and the starter is how Camel 4 runs in them. Plain Camel projects without Spring Boot stay refused by REQ-017. Reason: no default fits a plain Camel project better, and the starter gives the bean and context the analysis reads.
- Camel 4 only (assumption): Spring Boot 3.x runs Camel 4. Camel 3 with Spring Boot 2.x stays refused.
- The two libraries added are Apache HttpClient 5 and Retrofit (MINOR, user request): both are common and both already appear on the roadmap as "More HTTP libraries". The JDK `java.net.http` client and the Jersey client are not in 0.5.0 (see below).
- Camel decoration follows the existing nearest-wins rule (REQ-014); no new annotation is added.

## Out of scope (0.5.0)

- Camel XML and YAML DSL routes, and Camel projects without Spring Boot.
- Camel components other than `camel-http` for outgoing calls, and the Camel messaging components.
- Contracts of Camel routes written from an OpenAPI file (`camel-rest-openapi`).
- Apache HttpClient 4 and the asynchronous API of HttpClient 5.
- The JDK `java.net.http` client and the Jersey client: common, but not in this version (scope and verification effort; candidates for a later version).

## Known limitations (expected)

- A Camel URI or Retrofit path that is built from values known only at runtime is reported as unresolved (REQ-028), not guessed.
- Camel routes that call through a `direct:` or `seda:` route to an HTTP route are followed only as far as they are in the same project (assumption).
- Response fields and types are recorded only where the code gives a response type (REQ-181); for a call without one, a breaking change of a response field is not detected.

## Standalone Camel and XML routes (0.6.0)

Some Camel teams run Camel without Spring Boot, and many keep their routes in XML files. Both must get the same build-time checks as the Java DSL on Spring Boot.

### Users

- **Standalone Camel 4 teams**: Camel 4 in a plain Java project, routes in the Java DSL or in XML.
- **Camel teams with XML routes**: routes in XML files, on Spring Boot or standalone.

### Requirements

- REQ-127 (implemented): The plugin analyses Apache Camel 4 projects that do not use Spring Boot, with routes in the Java DSL (`RouteBuilder` classes of the project), with the same publish and verify goals and the same rules as REQ-116 to REQ-119.
- REQ-128 (implemented): The plugin analyses Camel routes written in XML (the Camel XML DSL) in Spring Boot and in standalone projects: `to` and `toD` with a readable URI, and `rest` verbs with their paths, parameters and types, recorded as REQ-117 and REQ-118 record them, with the response fields where the code gives a response type (REQ-181). Route files are the XML files of the project's main sources and resources whose root element is a Camel route element.
- REQ-129 (implemented): The provider of an XML route is named with `@ContractProvider` on the class that loads its file (through `@ImportResource`, or the class that starts the Camel context), nearest one wins as in REQ-014 and REQ-119; `@ContractServiceName` works unchanged. An XML route loaded by no decorated class falls under the rule for an undeclared provider (external, REQ-188).
- REQ-130 (implemented): A project that uses neither Spring Boot 3.x nor Apache Camel 4 still stops the build with a clear message (REQ-017). Standalone Apache Camel 3 projects are analysed (REQ-162); a Camel 3 project that uses Spring Boot also stops the build with a clear message.

### Decisions

- Provider of XML routes (MINOR): the class that loads the file carries the annotation, as Java code does. No new annotation and no new configuration key. Reason: one rule for every Camel route.
- Standalone detection (MINOR): the project is Camel 4 when it has the Camel 4 core dependency; RouteBuilder classes are found in the project's sources, not through a running Spring context.
- Camel 3 stays refused (assumption, as in REQ-017 for Spring Boot 2.x).
- REQ-017 rewritten at the 0.6.0 STATUS (REQ-127 to REQ-130 implemented).

### Out of scope (0.6.0)

- Camel YAML DSL routes, Camel 3, Camel components other than `camel-http` for outgoing calls, `camel-rest-openapi`.
- JDK `java.net.http` and Jersey clients (still postponed, see 0.5.0).

### Known limitations (expected)

- An XML route whose URI is built at runtime, or whose loading class is not found, is reported as unresolved or undeclared (REQ-028), not guessed.
- Standalone projects with routes loaded from other modules are read only inside the project (assumption).

## Camel YAML DSL, Camel 3 and other components (1.0.1)

The next analysis batch after certificates and sign-in (see [roadmap tasks](roadmap_tasks.md)). The Camel YAML DSL, Camel 3 and one more HTTP component moved from "out of scope" to delivered in 1.0.1 (REQ-161 to REQ-163).

### Users

- **Camel teams with YAML routes**: routes written in the Camel YAML DSL, on Spring Boot or standalone.
- **Camel 3 teams**: projects that still run Apache Camel 3 and need the same build-time checks.

### Requirements

- REQ-161 (implemented): The plugin analyses Apache Camel routes written in YAML (the Camel YAML DSL) in Spring Boot and in standalone projects, with `to`, `toD` and `rest` verbs recorded as REQ-128 records them, and the provider rule of REQ-129 applies to the class that loads the file.
- REQ-162 (implemented): The plugin analyses standalone Apache Camel 3 projects (without Spring Boot), with routes in the Java DSL, in XML and in YAML, with the same publish and verify goals, the same checks and the same rules as Camel 4 (REQ-116 to REQ-119, REQ-127 to REQ-129, REQ-161). A Camel 3 project that uses Spring Boot, of any version, still stops the build with a clear message. For standalone projects this replaces the refusal of REQ-130.
- REQ-163 (implemented): The plugin analyses calls made with the Camel `camel-ahc` component (the asynchronous HTTP client producer), recorded as REQ-117 records `camel-http`.

### Decisions

- Camel 3 runs standalone only, without Spring Boot 2.x (user, Q6); the component of REQ-163 is `camel-ahc` (user, Q7).
- The refusal of Camel 3 (REQ-130) stays in force until REQ-162 is built; then REQ-130 is rewritten.

### Out of scope (1.0.1)

- Camel 3 with Spring Boot 2.x (Spring Boot 2.x support, user Q6); Camel components other than `camel-ahc`; `camel-rest-openapi`; JDK `java.net.http` and Jersey clients.

### Known limitations (expected)

- YAML and Camel 3 routes built at runtime are reported as unresolved (REQ-028), not guessed.

## Requirements (1.1.0)

- REQ-181 (implemented): The response type and fields of the calls made with Apache HttpClient 5 (REQ-120), `camel-http` (REQ-117) and `camel-ahc` (REQ-163) are recorded in the same way as for the other libraries, so a breaking change of a response field is reported for them too. Accepted when a fixture with a response field removed from a service's published document fails the verify goal for each of the three libraries.

## Decisions (1.1.0)

- Only the response-field gap of these libraries is closed; the other analysis limits (other components, the JDK and Jersey clients, async HttpClient, Camel 3 with Spring Boot) stay as they are (MINOR).
