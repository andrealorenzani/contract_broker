# Business: Apache Camel and more HTTP libraries (0.5.0)

Teams that build integrations with Apache Camel call REST services from routes and expose REST endpoints through the Camel REST DSL. They want the same build-time contract checks as Spring Boot services. Apache HttpClient 5 and Retrofit are two other major Java HTTP libraries, common in Spring Boot services and not yet read by the plugin; they are added in the same version.

## Users

- **Apache Camel teams**: Camel 4 routes on Spring Boot 3.x or later, in Java DSL.
- **Teams using Apache HttpClient 5 or Retrofit** in Spring Boot 3.x or later services.

## Requirements

- REQ-116 (implemented): The plugin analyses Apache Camel 4 projects that run on Spring Boot 3.x or later through `camel-spring-boot-starter`, with routes written in the Java DSL (`RouteBuilder`). The same two goals, publish and verify, and the same checks apply as for Spring Boot projects.
- REQ-117 (implemented): Each HTTP or HTTPS endpoint of `camel-http` that a route calls (`to` and `toD` with a readable URI, and `ProducerTemplate` calls with a readable URI) is an outgoing call with its target provider, method, path, query parameters, headers and request body, as REQ-013 records them, with one limit: the response fields and types of these calls are not recorded (ADR-143, ADR-144), so a breaking change of a response field is not detected for them. A URI built only at runtime is unresolved (REQ-028).
- REQ-118 (implemented): The endpoints of the Camel REST DSL (`rest()` with its verbs, paths, path and query parameters, and its consumed and produced types) form the endpoint definition of the service, an OpenAPI document generated statically as REQ-011 requires.
- REQ-119 (implemented): `@ContractProvider("name")` decorates Camel calls in the same way as REQ-014: on a `RouteBuilder` class, on a method that builds an endpoint or a route, or on the `@Bean` that builds the Camel HTTP component or the `ProducerTemplate`. The nearest one wins. `@ContractServiceName` works unchanged.
- REQ-120 (implemented): The plugin analyses calls made with Apache HttpClient 5 through its classic API (`CloseableHttpClient` with `HttpGet`, `HttpPost` and the other request classes, or `ClassicRequestBuilder`), and records each call as REQ-013 requires, with one limit: the response fields and types of these calls are not recorded (ADR-143, ADR-144), so a breaking change of a response field is not detected for them. The provider is named as in REQ-014.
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
- Response fields and types of `camel-http` and HttpClient 5 calls are not recorded (ADR-143, ADR-144); a breaking change of a response field is not detected for them.
