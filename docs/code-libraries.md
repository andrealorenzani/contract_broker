# Code: Camel, HttpClient 5, Retrofit and local HTTPS

Implementation facts for the Camel 4 (Java DSL, XML routes, projects without Spring Boot), HttpClient 5 and Retrofit analysis, the skip switches of the plugin goals and the checks of HTTP and HTTPS on localhost. Design: [architecture-camel](architecture-camel.md). Requirements: REQ-017, REQ-116 to REQ-123, REQ-127 to REQ-130.

## Where each model is registered

All in `java/contract-analysis/src/main/java/.../analysis/clients/`; `Engine.library` dispatches on the owner of the called method.

| Library | Class | Dispatch | Notes |
|---|---|---|---|
| Apache HttpClient 5 (classic) | `HttpClient5Model` | owners under `org/apache/hc/client5/http/classic/methods/`, `ClassicRequestBuilder` (in `org.apache.hc.core5.http.io.support`), `HttpHost`, `CloseableHttpClient`, `HttpClient`, `HttpClientBuilder`, `HttpClients` | request classes (`HttpGet` ... `HttpTrace`) and `ClassicRequestBuilder.get/post/.../create(verb)`; `setUri`, `addHeader`, `setHeader`, `addParameter` (query for `GET`, `DELETE`, `HEAD`, `OPTIONS`, `TRACE`; for `POST`, `PUT`, `PATCH` without entity it is a form body), `setEntity` (`StringEntity` and `UrlEncodedFormEntity` give a `string` body, other entities an empty schema); the call is recorded at `execute` and `executeOpen`, with an `HttpHost` argument as base. The response type is read where the body is parsed (see "Response types"). |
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
- Limits: `BindingMode` and data format objects (`unmarshal(new JacksonDataFormat(..))`) are not read; a REST route without `outType` has no response schema; XML and YAML routes record no response type.

## Response types of HttpClient 5 and Camel

`ResponseModel` follows a response body, tagged with the key of its call (`Value.Typed.site`), to where the code gives it a type; `Engine.parsed` records that type as the call's response.

- Followed through: the response of `execute`/`executeOpen`, the argument of a response handler (lambda, method reference or object of the project), `BasicHttpClientResponseHandler`, the reply of a producer template, `Exchange`, `Message`, `HttpEntity`, `EntityUtils`, `InputStreamReader`, `BufferedReader`, `String`.
- Typed by: Jackson `readValue` (`Class` or `TypeReference`, `ObjectMapper`, `JsonMapper`, Jackson 2 and 3), `readerFor(..).readValue`, `getBody(Class)` of Camel; in a Java route `unmarshal().json(..)` and a `process` step of the project, while the body is still the response (another endpoint other than `log:` and `mock:`, `setBody`, `transform`, `marshal`, `split`, `choice`, `bean` and the like end that).
- A raw type (`String`, `byte[]`, `InputStream`, `Reader`, `Object`) says nothing. A body parsed into two types (result and error) records no response, so no false break is reported.
- Not followed: Gson and other parsers, `readTree`, a `Future` reply, a body kept in a field.

## Which projects are accepted

`contract-runner`'s `SupportedProject.require` runs before the analysis, with the versions of Camel and Spring Boot read from the artefacts:

1. Camel 4: accepted. Camel 3: accepted without Spring Boot, refused with it (`Apache Camel X is not supported with Spring Boot: ...`). Older Camel is refused.
2. No Camel: Spring Boot 3 or later is required.

Camel needs no change in the analysis between 3 and 4 or without Spring Boot: it is class-wide (`CamelModel`). Camel 3 also has `camel-ahc` (`ahc:` URIs and `AhcComponent`).

## Camel XML and YAML routes

- `clients.XmlRoutes` is called by `ClientAnalyzer.analyse` after the bytecode analysis. Its calls and unresolved calls join the others (and are numbered with them); its REST operations go through `Engine.rest`, so `EndpointExtractor` and the client definition do not change.
- Files: every `*.xml`, `*.yaml` and `*.yml` under the classes and resources directories (`ProjectClasses.directories()`). YAML DSL files are parsed as a stream (`clients/YamlRoutes`, no object construction, 1 MiB limit) into the same node tree as XML, so the rules below hold for both. An XML file is read only when its first 64 KiB hold the Camel namespace `http://camel.apache.org/schema/spring` and it has a `route`, `routes`, `routeContext`, `camelContext`, `rest` or `rests` element in that namespace. Other XML files are ignored without a warning.
- Parser: SAX, namespace aware, `disallow-doctype-decl`, external entities and DTD loading off, secure processing, no XInclude; the SAX events build a small tree (`XmlRoutes.Node`) that keeps the line of each element. A file over 1 MiB is skipped with `skipped, too large: <file>` (only when it is a Camel file); a DOCTYPE or a syntax error gives `cannot read the Camel routes of <file>: ...`. Both are warnings, never calls.
- Calls: `to`, `toD` and `wireTap` with a `uri` attribute. The URI is read by `CamelModel.read` (shared with the Java model: placeholders `{{key}}`, simple-language variables, endpoint options removed, `httpMethod=`), then `UrlResolver.resolve`. Per `route`: `setHeader CamelHttpMethod` with a `constant` or `simple` child sets the method (a computed one is unresolved), `CamelHttpUri/Path/Query` make later calls unresolved, other non-`Camel` header names are recorded (names only), `setBody`, `transform` and `marshal` make the call a `POST` with an empty body schema. A `to` inside a `rest` verb is a call too.
- Location of a call: class name = the resource path (`camel/routes.xml`), method = the route `id` or the element name, line = the line of the element.
- REST: `rest` (`path` or `uri`, `consumes`, `produces`) with `get`, `post`, `put`, `delete`, `patch`, `head` children (`path`/`uri`, `type`, `outType` as class names, `consumes`, `produces`, `param` with `name`, `type`, `dataType`, `required`) give `RestOperation` records like the Java REST DSL; `Foo[]` is an array.

## Provider of an XML file

A class loads a file when its `@ImportResource` (`value` or `locations`) names it, or when one of its string constants (field constants or `ldc`) is the file's path (prefixes `classpath:`, `classpath*:`, `file:` and a leading `/` ignored) and the class uses a type of `org/apache/camel/`. Among the loading classes, sorted by name, the first with `@ContractProvider` on itself or on an enclosing class (`Outer$Inner` then `Outer`) names the provider, with its `external` flag and severity. A file with no such class has no provider: it is treated like any provider that nothing declares. No annotation or option was added. `@ContractServiceName` is read as before.

## Test libraries

`contract-analysis` has these test-scope libraries, never shipped: `camel-core-model` and `camel-http` 4.18.6 (the last Camel line that runs on Spring Boot 3.5; 4.19 and later moved to Spring Boot 4 and JDK 21), `httpclient5` 5.6.5, `retrofit` 3.0.0 (its OkHttp 4 dependency is excluded because the module's tests hold OkHttp 5; the annotation package `retrofit2.http` is the same in 2.x and 3.x). The fixtures are compiled at test time as before (ADR-028). Deviation from the plan: the Camel Spring Boot BOM and starter are not on the test classpath (the analysis reads bytecode of `camel-core-model` and `camel-http` types only); the examples use the starter.

## Skip switches of the goals (confirmed from the plugin sources)

The goals are off by default (REQ-218): `contractbroker.skip` defaults to `true`, and a build turns them on with `-Dcontractbroker.skip=false` or `<contractbroker.skip>false</contractbroker.skip>` in its properties. The Gradle plugin has `contractBroker { skip = false }` or `-Pcontractbroker.skip=false` (both tasks are reported `SKIPPED` otherwise, `ContractBrokerPlugin`); the Flutter Gradle plugin has `contractBrokerFlutter { skip = false }` or `-Pcontractbroker.skip=false` (its tasks and the hooks on `test` and `assembleRelease` do nothing otherwise). The Dart command line has no switch.

`verify` runs in phase `test`, `publish` in phase `package` (`VerifyMojo`, `PublishMojo`).

| Switch | Effect |
|---|---|
| `contractbroker.skip` (default `true`; `-Dcontractbroker.skip=false` turns them on) | both goals do nothing (`AbstractContractMojo.execute`) |
| packaging `pom` | both goals do nothing (a project without code) |
| `-Dcontractbroker.publish=false` | `publish` only: "Publication is switched off." |
| branch other than `contractbroker.publishBranch` (default `main`) | `publish` only; with no readable branch (detached HEAD) it warns; `-Dcontractbroker.branch=main` forces the branch |
| a check set to `warn` or `ignore` (`brokenContract`, `unannotatedCall`, `unresolvedCall`, `unreachableBroker`) | the finding no longer fails the build |
| the lifecycle | `mvn test` runs `verify` only; `mvn package` and `mvn install` run both; `-DskipTests` and `-Dmaven.test.skip` do not skip either goal; a lifecycle that stops before `test` runs neither |

No offline mode: a goal that needs the broker and cannot reach it fails unless `unreachableBroker` is `warn` or `ignore`. The token is read from `contractbroker.token` (command line, settings or project property; never written in a POM) or `CONTRACTBROKER_TOKEN`; `publish` without a token fails; `verify` needs none for a broker that allows reads (existing rule).

## HTTP and HTTPS on localhost

- Plain HTTP is accepted only to the literal host `127.0.0.1` (`BrokerAddress.parse`): `http://localhost`, `http://[::1]`, `http://127.0.0.2` and every other plain URL stop the build with a message that names the rule. The broker serves it only when started with `--http-listen 127.0.0.1:<port>`; the example POMs use `http://127.0.0.1:8080`, so `scripts/example-run.sh` starts HTTPS on another port and the plain listener on 8080 (a manual run, not in CI).
- HTTPS: `contract_broker certificate` makes the authority and the server pair (names `localhost` and `127.0.0.1`), `serve` uses the server pair, and the plugin takes `https://127.0.0.1:<port>` with `caCertificate` (or `CONTRACTBROKER_CA_CERTIFICATE`) set to `ca.crt`; without it the build fails with `unreachable_broker ... PKIX path building failed`.
- The JDK trusts a self-signed leaf given as trust entry with or without `basicConstraints CA:TRUE` (Java test `aSelfSignedLocalhostCertificateIsTrustedThroughItsFileWithOrWithoutTheCaFlag`), so the authority of the command (`aServerCertificateSignedByTheAuthorityIsTrustedThroughTheAuthorityFileOnly`: keytool CA plus signed leaf) and the launcher's self-signed non-CA certificate both work as `caCertificate`. See [broker code](code-broker.md#the-certificate-command).
- `localhost` as a listen address stays refused (use `127.0.0.1`); the Host rule applies in plain mode only.
- `contractbroker.allowInsecureHttp` is ignored: a build that sets it warns. The note "the team token travels without encryption on this machine" is logged once per Maven session (`session.getUserProperties`).
- Not verified here: the real MySQL start of the README on a clean machine (the steps are checked as text by `tests/usage_steps.rs`).

## Tests

| Requirement | Tests |
|---|---|
| REQ-116 | `ConfigurationTest.aCamelProjectNeedsCamel4OrSpringBoot3`; `CamelAnalysisTest` |
| REQ-117 | `CamelAnalysisTest` (`httpEndpointsOfRoutesAreCalls`, `otherSchemesAreNotCallsAndRuntimeUrisAreUnresolved`, `aConstantAuthorizationValueIsNotPublished`, `producerTemplatesAreCalls`) |
| REQ-118 | `CamelAnalysisTest.theRestDslIsTheEndpointDefinition`, `aRestRouteThatBridgesToHttpIsACall` |
| REQ-119 | `CamelAnalysisTest.theNearestProviderWinsOnRoutesAndComponents`, `aProducerTemplateBeanNamesItsProvider` |
| REQ-120 | `HttpClient5AnalysisTest` |
| REQ-181 | `ResponseTypeAnalysisTest`, `VerifyResponseFieldTest` (the verify goal fails for each of the three libraries) |
| REQ-121 | `RetrofitAnalysisTest` |
| REQ-017, REQ-130, REQ-162 | `ConfigurationTest` (`aCamelProjectNeedsCamel4OrSpringBoot3`, `standaloneCamel4And3AreAcceptedAndCamel3WithSpringBootIsRefused`), `SupportedProjectTest` |
| REQ-127 | `CamelStandaloneTest`, `ConfigurationTest.standaloneCamel4And3AreAcceptedAndCamel3WithSpringBootIsRefused` |
| REQ-161, REQ-163 | `CamelYamlTest`, `Camel3AnalysisTest` (Camel 3 jars copied to `target/camel3` by the build) |
| REQ-128 | `CamelXmlTest` (calls, unresolved, REST, DOCTYPE and broken files, oversize file) |
| REQ-129 | `CamelXmlProviderTest` (loading class and nearest provider, alias, unlinked file) |
| REQ-122 | `CamelExampleTest` (the example sources analysed: endpoint and call), the CI job `example` (both examples compile), the manual run above |
| REQ-123 | `TrustedCertificatesTest` (two tests), `tests/broker/transport.rs::https_on_loopback_answers_to_localhost_and_the_ip_address_alike`, `tests/usage_steps.rs` |
| REQ-015, REQ-145 | `BrokerAddressTest`, `ConfigurationTest` (`plainHttpRunsOnlyToThisMachine...`, `theRemovedPropertyAllowInsecureHttp...`) |
