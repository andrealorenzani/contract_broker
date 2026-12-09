# Architecture: Apache Camel, Apache HttpClient 5 and Retrofit (0.5.0)

The Maven plugin reads three more HTTP libraries from the compiled classes. Each one is a model of the existing bytecode analysis (ASM, symbolic evaluation of the method, depth 3), like the OkHttp and RestTemplate models. Nothing is executed and no library class is loaded.

## Apache Camel 4 (REQ-116 to REQ-119, REQ-122)

- **Scope**: Camel 4 routes in Java DSL, in a Spring Boot 3.x or later project that uses `camel-spring-boot-starter`. The plugin finds the `RouteBuilder` subclasses of the project; a Camel project without Spring Boot stays refused (REQ-017).
- **Outgoing calls**: `to` and `toD` in the DSL (any class under `org/apache/camel/model/`) and `ProducerTemplate` `send*` and `request*` calls, when the URI is an `http` or `https` URI. The URI is resolved as the other detectors resolve URLs: constants, `${key}` and Camel's `{{key}}` placeholders from `application*.properties` and `application*.yml`. A runtime value, a `${header.x}` simple expression or an unknown key is `unresolved` (REQ-028), which fails the build by default.
- **Published URI**: the path and the query parameter names; user information (`user:password@`) is never published.
- **Routes**: a `direct:` or `seda:` route does not change the analysis; each HTTP call is found where it is written in the `RouteBuilder`.
- **REST DSL (REQ-118)**: `rest(base)` with its verbs (`get`, `post`, `put`, `patch`, `delete`, `head`), the path with `{name}` parameters, `param()` of kind path, query, header and body, `outType`, `type`, `consumes` and `produces`. The result is the endpoint definition of the service (OpenAPI, generated statically as in REQ-011). A missing type gives no schema.
- **Decoration (REQ-119)**: `@ContractProvider("name")` on the `RouteBuilder` class, on a method that builds an endpoint or a route, or on the `@Bean` that builds the Camel HTTP component or the `ProducerTemplate`. The nearest annotation wins (REQ-014). No new annotation.
- **Example (REQ-122)**: `example/camel-producer` (REST DSL service, the booking case) and `example/camel-consumer` (calls with `camel-http`), publishing and verified as the Spring Boot example.

## Apache HttpClient 5, classic API (REQ-120)

- Request objects with a constant URI: `HttpGet`, `HttpPost`, `HttpPut`, `HttpPatch`, `HttpDelete`, `HttpHead`, `HttpOptions`, `HttpTrace`, and `ClassicRequestBuilder.get`, `post` and the other verbs with `build()`; `addParameter` and `addHeader` add query and header names.
- The call is recorded at `CloseableHttpClient.execute(ClassicHttpRequest)`, and at `execute(HttpHost, ...)` with a constant host.
- Provider name: `@ContractProvider` as in REQ-014.
- **Not in 0.5.0**: the asynchronous API, HttpClient 4, and the response fields (the call is recorded without them, as for OkHttp; the fields are recorded from 1.1.0, REQ-181).

## Retrofit (REQ-121)

- The interface of the client: methods annotated `@GET`, `@POST`, `@PUT`, `@PATCH`, `@DELETE`, `@HEAD` or `@HTTP(method, path)`; parameters `@Path`, `@Query`, `@Header` and `@Body`. The annotation values are read from the class bytes.
- The base URL: the `Retrofit.Builder().baseUrl(...)` chain in the bean method that calls `retrofit.create(Interface.class)`; the provider is named on the interface or on that `@Bean` (REQ-014).
- The response type comes from the generic return type `Call<T>` (and the one-type-argument reactive types of Retrofit's adapters).
- Retrofit 2.x and 3.x use the same `retrofit2.http` annotations (assumption, checked by the fixtures).

## Decisions (0.5.0)

- **Camel with and without the Spring Boot starter** (MINOR, business): the plugin already reads Spring Boot projects; standalone Camel 4 and the XML DSL are built in 0.6.0; the YAML DSL is postponed.
- **Models inside the existing analysis, no runtime dependency**: the three libraries are test-scope libraries of the fixtures; the shipped plugin gains no dependency (ADR-148).
- **Response fields for HttpClient 5 and Camel** (TECHNICAL, ADR-143 and ADR-144): recorded from 1.1.0 where the code gives a response type (REQ-181); before, a breaking change of a response field used by a consumer was not detected for these calls, the same limit as OkHttp. Reason of that earlier limit: response types need a deeper trace of the deserialiser than one method.
- **Camel placeholders `{{key}}` read like `${key}`** (ADR-142): the same configuration files and rules as REQ-012; Camel's runtime property component is not run.

## Security

- The analysed project's code and routes never run; only bytes are read (ADR-016).
- No user information of a URI is published; only `http` and `https` URIs become calls.
- Header and query values follow the rule of the existing detectors; no constant credential is published by design (checked by a test).
- From 0.6.1 the decorations and the plugin share one broker-URL rule: `https://` to any host, `http://` only to `127.0.0.1` (ADR-175); the team token is never sent to another plain address.

## Limits

- A URI or path built at run time is unresolved and fails the build by default (REQ-028, REQ-024).
- Camel `direct:` and `seda:` links are not followed; a `to` inside any route is found.
- Constant propagation depth 3 applies to helper methods, as for the other libraries.
- Camel 4.19 and later `camel-spring-boot-starter` need Spring Boot 4 and JDK 21 (release notes); the plugin reads their bytecode with Java 17 and is not affected, but the example and fixtures use the last Spring Boot 3 line.
