# Usage: decoration

The annotations of `contract-annotations` tell the plugin which provider an HTTP call goes to, and which name a service has. The calls themselves are read from the compiled code at build time: the decorations do not change what the application does.

- `@ContractProvider("name")` names the provider of the calls made with a client. It takes a service name or an alias. It goes on a client class, a client method, a Feign or `@HttpExchange` interface, a Camel route class, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.
- `@ContractServiceName("name")` gives the service an alias, on the Spring Boot application class (see [service aliases](#service-aliases)).

## Spring RestTemplate, RestClient and WebClient

Put the annotation on the `@Bean` that builds the client; every call made with it goes to the provider:

```java
@Bean
@ContractProvider("BookingEngine")
RestTemplate bookings() {
  return new RestTemplate();
}
```

The same applies to the `RestClient` and `WebClient` beans. The plugin also follows the clients set up in configuration classes and in the application properties (for example base URLs).

## Spring @HttpExchange and OpenFeign interfaces

Put the annotation on the interface:

```java
@ContractProvider("BookingEngine")
@HttpExchange("/bookings")
public interface BookingClient {
  // the methods of the interface, as usual
}
```

For an OpenFeign client, put the annotation on the `@FeignClient` interface in the same way. The plugin reads these interfaces from their annotations, which must be in the project itself.

## Apache Camel 3 and 4 (Java DSL and YAML)

Put the annotation on the `RouteBuilder` class, so that every HTTP call of its routes goes to the provider. This is the consumer of the [Camel example](../example/README.md):

```java
@Component
@ContractProvider("CamelBookingEngine")
public class GuestRoutes extends RouteBuilder {
  @Override
  public void configure() {
    rest("/guests").get("/{booking}").to("direct:guest");
    from("direct:guest")
        .removeHeaders("CamelHttp*")
        .toD("{{booking.url}}/bookings/${header.booking}?bridgeEndpoint=true");
  }
}
```

What the plugin reads (Camel 4, with the starter on Spring Boot 3.x or later, or standalone without Spring Boot; Camel 3 standalone, without Spring Boot):

- Routes: `to`, `toD`, `enrich`, `pollEnrich`, `wireTap`, `inOut` and `inOnly` with an `http:` or `https:` URI are calls. Other schemes (`direct:`, `seda:`, `file:`, `jms:`) are not calls and are not recorded.
- Placeholders `{{key}}` are resolved from the application files; a missing key leaves the call unresolved. `${header.x}`, `${headers.x}`, `${exchangeProperty.x}` and `${variable.x}` after the host become a path variable `{x}`; any other expression, or a URI known only at run time, leaves the call unresolved.
- Method: `httpMethod=` in the URI, else a constant `CamelHttpMethod` header (`constant("POST")` or `simple("POST")`), else `POST` when the route has `setBody`, `transform` or `marshal`, else `GET`. The last rule is an assumption of the analysis: camel-http sends `POST` when there is a body. A header `CamelHttpUri`, `CamelHttpPath` or `CamelHttpQuery` leaves the call unresolved.
- `ProducerTemplate` and `FluentProducerTemplate` calls with a String URI are calls too.
- REST DSL: `rest(base)` with `get`, `post`, `put`, `delete`, `patch`, `head` or `verb(name, path)` describes the endpoints of the service, with `consumes`, `produces`, `type(Class)`, `outType(Class)` and `param()`. A `to("http://...")` on a REST operation is a call.
- Limits: the response of a Camel call carries no fields; `BindingMode` and JSON data formats are not read; a REST route without `outType` has no response schema; routes written in YAML are read with the same rules as the Java and XML DSLs.

## Apache HttpClient 5 (classic API)

Put the annotation on the `@Bean` that builds the client:

```java
@Bean
@ContractProvider("BookingEngine")
CloseableHttpClient bookings() {
  return HttpClients.createDefault();
}
```

The request classes (`HttpGet`, `HttpPost`, ...) and `ClassicRequestBuilder` are read, with their headers, query parameters and form or string bodies. A call is recorded at `execute` and `executeOpen`. The response type and its fields are recorded where the code gives a response type (REQ-181); not for Gson, `readTree`, XML and YAML routes, data format objects, Future replies or fields, see [limitations](usage-limitations.md).

## Retrofit 2 and 3

Put the annotation on the `@Bean` that builds the `Retrofit` client:

```java
@Bean
@ContractProvider("BookingEngine")
Retrofit bookings() {
  return new Retrofit.Builder().baseUrl("http://127.0.0.1:8080/").build();
}
```

The interfaces bound with `create(X.class)` are read from their `@GET`, `@POST`, `@PUT`, `@PATCH`, `@DELETE`, `@HEAD`, `@OPTIONS` and `@HTTP` annotations, with `@Path`, `@Query`, `@Header`, `@Headers`, `@Body`, `@Field` and `@Part`. `@Url`, `@QueryMap`, `@QueryName` and `@HeaderMap` leave the call unresolved. The response type is the first type argument of `Call`, `Response`, `CompletableFuture`, RxJava or `Mono`.

## Service aliases

`@ContractServiceName("name")` on the Spring Boot application class gives the service an alias, published with the service. An alias is unique in the broker: a second service that claims it is refused when it publishes. `@ContractProvider` accepts a service name or an alias; a name that matches nothing fails the build as before.

## Naming the target of a call

Mark the provider with `@ContractProvider("name")`, on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.

## External providers

A provider that is not a service of the broker can be given a Swagger file with `externalSwaggers` (for example `<payments>src/contracts/payments.yaml</payments>`). A file declared in the POM takes precedence over the file held by the broker, and a declared file that cannot be used fails the calls. A file in the folder `externalSwaggerDirectory` (plugin setting), named after the provider, is used when the POM declares no file for that provider.

## Path parameters

Path parameters are compared by position, not by name: `/users/{id}` and `/users/{userId}` describe the same path.

