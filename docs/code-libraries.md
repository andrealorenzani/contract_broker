# Code: Camel, HttpClient 5, Retrofit and local HTTPS (0.5.0)

Implementation facts for the three new libraries of the analysis, the skip switches of the plugin goals and the checks of HTTP and HTTPS on localhost. Requirements: REQ-116 to REQ-123.

## Where each model is registered

All in `java/contract-analysis/src/main/java/.../analysis/clients/`; `Engine.library` dispatches on the owner of the called method.

| Library | Class | Dispatch | Notes |
|---|---|---|---|
| Apache HttpClient 5 (classic) | `HttpClient5Model` | owners under `org/apache/hc/client5/http/classic/methods/`, `ClassicRequestBuilder` (in `org.apache.hc.core5.http.io.support`), `HttpHost`, `CloseableHttpClient`, `HttpClient`, `HttpClientBuilder`, `HttpClients` | request classes (`HttpGet` ... `HttpTrace`) and `ClassicRequestBuilder.get/post/.../create(verb)`; `setUri`, `addHeader`, `setHeader`, `addParameter` (query for `GET`, `DELETE`, `HEAD`, `OPTIONS`, `TRACE`; for `POST`, `PUT`, `PATCH` without entity it is a form body), `setEntity` (`StringEntity` and `UrlEncodedFormEntity` give a `string` body, other entities an empty schema); the call is recorded at `execute` and `executeOpen`, with an `HttpHost` argument as base. The response is not recorded. |
| Retrofit 2 and 3 | `RetrofitModel` | `retrofit2/Retrofit` and `Retrofit$Builder`; interfaces from `InterfaceClients` | `baseUrl(String)` on the builder chain; `create(X.class)` binds the interface to the client in `Proxies.bind` (the same map as `HttpServiceProxyFactory`); `ClientAnalyzer` runs the methods that call `create` first, as for `createClient`. Verbs `@GET`, `@POST`, `@PUT`, `@PATCH`, `@DELETE`, `@HEAD`, `@OPTIONS`, `@HTTP(method, path)`; `@Path`, `@Query`, `@Header`, `@Headers`, `@Body`, `@Field`, `@Part`; `@Url`, `@QueryMap`, `@QueryName`, `@HeaderMap` make the call unresolved. The response type is the first type argument of `Call`, `Response`, `CompletableFuture`, RxJava and `Mono`. |
| Apache Camel 4 | `CamelModel`, `CamelRest` | any owner under `org/apache/camel/`, and any call that returns a Camel type and is not a method of the project (so `from(...)` inherited from `RouteBuilder` is modelled, a project helper that returns a route is followed) | see below |

`ClientTypes` maps `CloseableHttpClient`, `HttpClient`, `HttpClientBuilder`, `Retrofit`, `Retrofit$Builder`, `ProducerTemplate` and `FluentProducerTemplate` to the library names `httpclient5`, `retrofit` and `camel`, so `Injection` builds the client of a `@Bean` and takes the `@ContractProvider` of the bean (REQ-014, REQ-119, REQ-120, REQ-121).

## Camel

- `configure()` of a `RouteBuilder` is evaluated like any method; nothing runs. The route object (`from(...)`) is an `Obj` of kind `camelRoute`; `setHeader`, `setBody`, `transform` and `marshal` change it, every other step returns the same route.
- Steps with an endpoint URI: `to`, `toD`, `enrich`, `pollEnrich`, `wireTap`, `inOut`, `inOnly`. Only `http` and `https` URIs are calls (`http:host/p` without `//` is accepted); other schemes (`direct:`, `seda:`, `file:`, `jms:`) are ignored without a record.
- URI text: `{{key}}` placeholders are resolved from the application files (`ApplicationConfig.resolvePlaceholders`; a missing key makes the call unresolved). `${header.x}`, `${headers.x}`, `${exchangeProperty.x}` and `${variable.x}` after the host become the path variable `{x}`; any other simple-language expression, or one in the host, makes the call unresolved; a URI that is only known at run time is unresolved (REQ-028).
- Method: `httpMethod=` in the URI, else a constant `CamelHttpMethod` header (`setHeader(Exchange.HTTP_METHOD, constant("POST"))` or `simple("POST")`), else `POST` when the route has `setBody`, `transform` or `marshal`, else `GET` (assumption of the analysis: camel-http sends `POST` when there is a body). A header `CamelHttpUri`, `CamelHttpPath` or `CamelHttpQuery` makes the call unresolved.
- Endpoint options of camel-http (`bridgeEndpoint`, `throwExceptionOnFailure`, `httpMethod`, timeouts, `httpClient.*`, ...) are not query parameters. User information in the URI (`user:secret@`) is never published; values of headers are never published (names and types only).
- `ProducerTemplate` (`send*`, `request*`, `asyncSend*`, `asyncRequest*` with a String URI as first argument; a name with `Body` means `POST`; `sendBodyAndHeader` honours `CamelHttpMethod`; a `Class` argument gives the response type) and `FluentProducerTemplate` (`to`, `withBody`, `withHeader`, then `send` or `request`).
- Provider: nearest `@ContractProvider` of the method, then the `RouteBuilder` class (the frame stack, as REQ-014), then the template bean, then a `@Bean` that returns `HttpComponent` (`Injection.componentProvider`).
- REST DSL: `rest(base)` starts a chain (`camelRest`); `get`, `post`, `put`, `delete`, `patch`, `head` and `verb(name, path)` start an operation; `consumes`, `produces`, `type(Class)`, `outType(Class)`, `param()...endParam()` fill it (parameter kinds `path`, `query`, `header`, `body`; Camel 4 names the parameter class `ParamDefinition`, older ones `RestOperationParamDefinition`, both are accepted). `Engine.rest` keeps the richest state of each `verb path`; `ClientAnalyzer.Result.rest()` feeds `EndpointExtractor.extract(service, version, rest)`, which adds the operations to the OpenAPI document. The path is prefixed with `server.servlet.context-path` and `camel.rest.context-path` (or `camel.servlet.mapping.context-path` without `/*`). `to("http://...")` on a REST operation is a call.
- Limits: the response of Camel and HttpClient 5 calls carries no fields (the caller's reads are not followed); `BindingMode` and JSON data formats are not read; a REST route without `outType` has no response schema; Camel routes in the XML or YAML DSL are not read; a project with Camel but without Spring Boot is refused by REQ-017 (the starter brings `spring-boot`).

## Test libraries

`contract-analysis` has these test-scope libraries, never shipped: `camel-core-model` and `camel-http` 4.18.6 (the last Camel line that runs on Spring Boot 3.5; 4.19 and later moved to Spring Boot 4 and JDK 21), `httpclient5` 5.6.5, `retrofit` 3.0.0 (its OkHttp 4 dependency is excluded because the module's tests hold OkHttp 5; the annotation package `retrofit2.http` is the same in 2.x and 3.x). The fixtures are compiled at test time as before (ADR-028). Deviation from the plan: the Camel Spring Boot BOM and starter are not on the test classpath (the analysis reads bytecode of `camel-core-model` and `camel-http` types only); the examples use the starter.

## Skip switches of the goals (confirmed from the plugin sources)

`verify` runs in phase `test`, `publish` in phase `package` (`VerifyMojo`, `PublishMojo`).

| Switch | Effect |
|---|---|
| `-Dcontractbroker.skip=true` (or `<skip>true</skip>` in the plugin configuration) | both goals do nothing (`AbstractContractMojo.execute`) |
| packaging `pom` | both goals do nothing (a project without code) |
| `-Dcontractbroker.publish=false` | `publish` only: "Publication is switched off." |
| branch other than `contractbroker.publishBranch` (default `main`) | `publish` only; with no readable branch (detached HEAD) it warns; `-Dcontractbroker.branch=main` forces the branch |
| a check set to `warn` or `ignore` (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `undeclaredProvider`, `unreachableBroker`) | the finding no longer fails the build |
| the lifecycle | `mvn test` runs `verify` only; `mvn package` and `mvn install` run both; `-DskipTests` and `-Dmaven.test.skip` do not skip either goal; a lifecycle that stops before `test` runs neither |

No offline mode: a goal that needs the broker and cannot reach it fails unless `unreachableBroker` is `warn` or `ignore`. The token is read from `contractbroker.token` (command line, settings or project property; never written in a POM) or `CONTRACTBROKER_TOKEN`; `publish` without a token fails; `verify` needs none for a broker that allows reads (existing rule).

## HTTP and HTTPS on localhost (REQ-123), checked

Run on this machine with the debug binary, a SQLite database, and the Camel examples built from this repository:

- Plain HTTP: `contract_broker serve` on `127.0.0.1:8080` (the default); both Camel examples verify and publish (`1 passed` for the consumer). `http://localhost:<port>` and `http://127.0.0.1:<port>` are both accepted; plain HTTP to loopback gives no warning.
- HTTPS: `openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -keyout tls.key -out tls.crt -days 30 -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" -addext "basicConstraints=critical,CA:TRUE"` (run after `umask 077`; the key and the certificate came out as mode `0600`); `CONTRACTBROKER_LISTEN=127.0.0.1:8443 CONTRACTBROKER_TLS_CERT=tls.crt CONTRACTBROKER_TLS_KEY=tls.key contract_broker serve`. `curl --cacert tls.crt` reaches `https://localhost:8443` and `https://127.0.0.1:8443`. The plugin with `-Dcontractbroker.url=https://localhost:8443` (in the examples the URL is in the POM) and `-Dcontractbroker.caCertificate=tls.crt` (or `CONTRACTBROKER_CA_CERTIFICATE`) verifies and publishes; without the certificate the build fails with `unreachable_broker ... PKIX path building failed`.
- `localhost` as a listen address stays refused (use `127.0.0.1`); the Host rule applies in plain mode only (test `https_on_loopback_answers_to_localhost_and_the_ip_address_alike`).
- The JDK trusts a self-signed leaf given as trust entry with or without `basicConstraints CA:TRUE` (Java test `aSelfSignedLocalhostCertificateIsTrustedThroughItsFileWithOrWithoutTheCaFlag`: keytool certificate with and without `-ext bc:c`, served by the JDK `HttpsServer`, reached through `localhost` and `127.0.0.1`; refused without `caCertificate`). So the certificate of the double-click launcher (no CA flag) can be used as `caCertificate`; the `CA:TRUE` form is not required (ADR-146, ADR-147 resolved).
- Not verified here: MySQL in Docker (the steps used SQLite; a PostgreSQL container was already running on the machine and was not touched).

## Tests

| Requirement | Tests |
|---|---|
| REQ-116 | `ConfigurationTest.aCamelProjectIsAcceptedThroughTheSpringBootStarterOnly`; `CamelAnalysisTest` |
| REQ-117 | `CamelAnalysisTest` (`httpEndpointsOfRoutesAreCalls`, `otherSchemesAreNotCallsAndRuntimeUrisAreUnresolved`, `aConstantAuthorizationValueIsNotPublished`, `producerTemplatesAreCalls`) |
| REQ-118 | `CamelAnalysisTest.theRestDslIsTheEndpointDefinition`, `aRestRouteThatBridgesToHttpIsACall` |
| REQ-119 | `CamelAnalysisTest.theNearestProviderWinsOnRoutesAndComponents`, `aProducerTemplateBeanNamesItsProvider` |
| REQ-120 | `HttpClient5AnalysisTest` |
| REQ-121 | `RetrofitAnalysisTest` |
| REQ-122 | `CamelExampleTest` (the example sources analysed: endpoint and call), the CI job `example` (both examples compile), the manual run above |
| REQ-123 | `TrustedCertificatesTest` (two tests), `tests/broker/transport.rs::https_on_loopback_answers_to_localhost_and_the_ip_address_alike` |
