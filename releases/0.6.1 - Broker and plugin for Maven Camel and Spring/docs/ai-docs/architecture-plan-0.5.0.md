# PLAN 0.5.0 (Camel 4, HttpClient 5, Retrofit, localhost HTTP and HTTPS, README and usage)

Status: PLAN done, not built. Business: REQ-116 to REQ-122 (docs/business-camel.md), REQ-123 (docs/business-usage.md), documentation items in docs/business-usage.md. ADRs: ADR-140 to ADR-151 (ai-docs/architecture.md). Human docs: docs/architecture-libraries.md, docs/architecture-localhost.md. No question open (no SEVERE item; every ambiguity is a TECHNICAL decision below).

## Scope of the code change

| Area | Change | REQ |
|---|---|---|
| `contract-analysis` (`clients`, `analysis`) | three library models: `CamelModel`, `HttpClient5Model`, `RetrofitModel`; route discovery of `RouteBuilder` subclasses; REST DSL endpoints added to `EndpointExtractor`; `{{key}}` placeholders in `UrlResolver` | 116, 117, 118, 120, 121 |
| `contract-analysis` (decoration) | nearest-wins over the new elements (RouteBuilder class, method, `@Bean`, Retrofit interface) | 119, 121 |
| `contract-annotations`, `contract-core`, `contract-broker-client`, `contract-maven-plugin` | no change expected (same wire format `schemaVersion` 1; plugin runtime dependencies unchanged) | all |
| `contract-analysis` tests and fixtures | test-scope libraries and fixture sources (compiled at test time, ADR-028) | all |
| `example/camel-producer`, `example/camel-consumer` | new example projects outside the reactor, like `example/producer` and `example/consumer` | 122 |
| Rust broker (`src/transport`, tests) | no behaviour change expected; test of HTTPS on loopback with a `localhost` certificate and of the Host rule in HTTPS mode, added if missing | 123 |
| Documentation | README rewrite, `docs/usage*.md`, `example/README.md`, architecture docs (Documenter for README and usage; architect for `architecture*`) | 123 and documentation items |

## Components and data flow (0.5.0 additions)

```
compiled classes (target/classes) ─ ASM bytes ─▶ ClassReader
  ├─ RouteBuilder subclass ─▶ configure() ─▶ Interpreter ─▶ CamelModel ─▶ calls (to, toD, ProducerTemplate)
  │                                                     └▶ REST DSL ─▶ EndpointExtractor ─▶ OpenAPI endpoint definition
  ├─ method with new HttpGet/HttpPost/ClassicRequestBuilder ─▶ HttpClient5Model ─▶ calls
  └─ Retrofit interface (proxy from retrofit.create in a @Bean) ─▶ RetrofitModel ─▶ calls
                                   │
                    UrlResolver (`${key}` and `{{key}}` from application*.properties|yml; holes = unresolved)
                                   │
                    client definition (schemaVersion 1, unchanged) ─▶ publish / verify (unchanged)
```

- The models plug into the existing abstract interpreter (`Engine`, `Interpreter`, `Frame`, `Value`, `Obj`, `Models`) the same way `OkHttpModel` and `RestTemplateModel` do. No new analysis technique.
- Camel routes are never executed; `configure()` is evaluated symbolically with the existing limits (method plus helper calls to depth 3).
- Retrofit annotations and Camel model classes are read as bytes (ASM annotation values); no Retrofit, HttpClient or Camel class is loaded (ADR-016).

## Ordered steps for the Principal Engineer

1. **Read the seams** (no build): `clients/Engine.java`, `Interpreter.java`, `Models.java`, `OkHttpModel.java`, `InterfaceClients.java`, `Proxies.java`, `UrlResolver.java`, `EndpointExtractor.java`, `ClientAnalyzer.java`. Record in `ai-docs/code.md` where each model is registered.
2. **Test dependencies** in `java/contract-analysis/pom.xml` (all `test` scope, nothing shipped): `httpclient5` 5.6.5; `retrofit` 3.0.0 (if the `retrofit2.http` annotations or `Call` differ from 2.x, use 2.12.0 and record it, ADR-148); Camel: import `org.apache.camel.springboot:camel-spring-boot-bom` with the newest 4.x release that still runs on Spring Boot 3.5.x (4.18.x expected; 4.19 and later moved `camel-spring-boot` to Spring Boot 4 and JDK 21, verify on the release notes), plus `camel-spring-boot-starter` and `camel-http`. Check `mvn dependency:tree` for a clash with the Spring 6.2 test libraries and the existing enforcer-style rules of the module.
3. **Fixtures** (sources under the module's test fixture folder, compiled at test time by build-helper, ADR-028): a Camel project with one `RouteBuilder` (`to`, `toD`, `ProducerTemplate`, `rest()` DSL with verbs, `param()`, `outType`, `consumes`, `produces`), a `@Bean` that builds the Camel component, an Apache HttpClient 5 classic client (`HttpGet`, `HttpPost`, `ClassicRequestBuilder`, `execute`), a Retrofit interface (`@GET`, `@POST`, `@HTTP`, `@Path`, `@Query`, `@Header`, `@Body`, `Call<T>`) created in a `@Bean`, and a non-Spring Camel class (must be refused by REQ-017).
4. **Discovery**: a `RouteBuilder` subclass (superclass chain read with ASM, no load) is analysed through its `configure()` method; Camel REST definitions are emitted through `EndpointExtractor` for the OpenAPI document (REQ-011, REQ-118).
5. **CamelModel** (REQ-117, REQ-119): owners under `org/apache/camel/model/` for `to` and `toD`, `ProducerTemplate` `send*` and `request*` for the URI argument; only `http` and `https` schemes (camel-http); constant or `{{key}}`-resolved URIs are calls; `${...}` (simple language) and runtime-built URIs are `unresolved` (REQ-028); userinfo removed before the call is written; a `direct:` or `seda:` route does not change the analysis (its HTTP calls are found where they are written).
6. **REST DSL** (REQ-118): `rest(base)` joined with the verb path; `{name}` path parameters; `param()` of kind query, header, path and body; `outType`, `type` and the `Class` constants give the schemas through `SchemaBuilder`; `consumes` and `produces` give the media types; a missing type gives no schema, not a guess.
7. **HttpClient5Model** (REQ-120): request constructors with a constant URI (`HttpGet`, `HttpPost`, `HttpPut`, `HttpPatch`, `HttpDelete`, `HttpHead`, `HttpOptions`, `HttpTrace`), `ClassicRequestBuilder.get/post/...(String).build()`, `addParameter`, `addHeader`; emit at `CloseableHttpClient.execute(ClassicHttpRequest)`; `execute(HttpHost, ...)` with a constant host joined to the path. Async API and HttpClient 4 are not analysed (business scope); the response carries no fields (limitation, ADR-144).
8. **RetrofitModel** (REQ-121): the proxy created by `Retrofit.create(X.class)` in a bean method; base URL from the `Retrofit.Builder().baseUrl(String)` chain in the same method, else the provider of the bean; methods annotated with the verbs and `@HTTP(method, path)` read from annotation values; parameters from `@Path`, `@Query`, `@Header`, `@Body`; the response type from the generic return type `Call<T>` (and `Single`, `Maybe`, `Observable`, `Flowable` if the signature has one type argument); unknown otherwise.
9. **Decoration** (REQ-119, REQ-121): nearest annotated element that encloses the instruction: method, then class (RouteBuilder or interface), then the `@Bean` method that builds the component or the proxy. `@ContractServiceName` unchanged.
10. **Placeholders and URIs** (REQ-117, REQ-123): `UrlResolver` accepts `{{key}}` (Camel property placeholders) from the same files and rules as `${key}` (REQ-012); a key missing in all files is unknown.
11. **Plugin HTTPS trust test** (REQ-105 existing, REQ-123): a Java test creates a self-signed certificate for `localhost` and `127.0.0.1` with `keytool -genkeypair -ext san=dns:localhost,ip:127.0.0.1 -ext bc:c` into a temporary directory, exports it with `-exportcert -rfc`, starts `com.sun.net.httpserver.HttpsServer` (JDK, no dependency) and checks that the plugin's HTTP client with `caCertificate` reaches `https://localhost:<port>`; without `caCertificate` the handshake fails. Also one test with the certificate without the `bc:c` extension to record the JDK behaviour (ADR-147).
12. **Rust check** (REQ-123): a test that `serve` in HTTPS mode with a certificate for `localhost` and `127.0.0.1` answers a request with `Host: localhost:<port>` (the Host rule of ADR-071 is for plain mode only); add it to the existing transport tests if missing. No new listen rule (`localhost` stays refused as a listen address, ADR-060 family).
13. **Examples** (REQ-122): `example/camel-producer` (REST DSL service, booking case of REQ-061) and `example/camel-consumer` (`camel-http` calls to the producer, `@ContractProvider` on the RouteBuilder); POMs publish and verify as the Spring Boot example does (REQ-080); the Spring Boot version of the example is the Boot 3.5 line; `example/README.md` gets a Camel section (Documenter).
14. **Verification of the documented steps** (manual, Principal Engineer, once): run the README steps on the local machine (MySQL in Docker, plain HTTP on `127.0.0.1`), then the HTTPS variant with the `openssl` certificate of `docs/usage-broker.md`, and the plugin with `caCertificate`; confirm the skip switches listed in `docs/usage-plugin.md` against `contract-maven-plugin` sources (business decision: "Skip switches"). Report results; mismatches go to `## Future work`.
15. **Tests with annotations** (feature coverage): each Java test that covers a REQ carries `// covers: REQ-NNN` (see the table below). Rust test for REQ-123 carries the same annotation.
16. **Quality suite** (Principal Engineer, once at the end): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `scripts/coverage.sh --fail-under 85`, `scripts/java-coverage.sh --fail-under 85`, `scripts/feature-coverage.sh`; report Rust and Java line coverage and feature coverage.

## Tests per requirement

| REQ | Test (fixture or unit) |
|---|---|
| REQ-116 | Camel project with the starter: the RouteBuilder is analysed; the non-Spring Camel fixture is refused (REQ-017) |
| REQ-117 | `to("http://…?x=1")` is a call with method, path, query names; `toD` with `{{host}}` resolves; `toD("${header.x}")` unresolved; `ProducerTemplate.requestBody("https://…")` recorded; `to("direct:a")` and `to("file:…")` not calls; `http://user:secret@host/…` published without userinfo |
| REQ-118 | REST DSL fixture: paths joined with the base, `{id}` path parameter, query parameter, `consumes`/`produces`, `outType` schema; OpenAPI document checked for the paths and schema names |
| REQ-119 | nearest-wins: method annotation beats class annotation on the RouteBuilder; `@Bean` annotation used for a `ProducerTemplate` call inside the bean method; `@ContractServiceName` on the application class sets the service alias |
| REQ-120 | `HttpGet` with constant URI and `execute` recorded; `ClassicRequestBuilder.post(…).build()` recorded with body schema; provider from `@ContractProvider`; response absent (limitation test documents it) |
| REQ-121 | Retrofit interface: each verb and `@HTTP` mapped; `@Path`, `@Query`, `@Header`, `@Body` recorded; response type from `Call<T>`; provider from interface and from `@Bean` |
| REQ-122 | examples build; publish and verify run against a local broker (manual, Principal Engineer, step 13 and 14) |
| REQ-123 | plugin trust test with keytool certificate over `HttpsServer` (with and without `caCertificate`); plain HTTP reaches the same test server; Rust HTTPS test with `localhost` Host |

## NFR targets (assumptions unless measured by `scripts/measure.sh`)

- Plugin analysis time: the three models add at most 20% to the analysis of the 500-class measurement project; the 60 s target of 0.4.1 stays (assumption, measured at release into `docs/architecture-measures.md`).
- Memory: no cache added; the per-method frame and depth 3 unchanged.
- Shipped artefacts: no new runtime dependency; the shaded plugin jar grows by the new classes only (measured at release).
- Determinism: the same bytecode gives the same client definition (sorted calls, as today).
- Documentation: README steps copy-pasteable on a clean machine with the stated prerequisites (manual check, not in CI).

## Security points (0.5.0)

- Analysis only: no class of the project or of the libraries is loaded; no Camel route, Retrofit proxy or HTTP request is executed.
- URIs: userinfo (`user:password@`) is never published; schemes other than `http` and `https` are not calls. Header and query values follow the existing detectors' rule (names and types recorded, see `docs/architecture-security.md`); the Principal Engineer confirms that no constant `Authorization` value is published (test in REQ-117).
- Plugin trust: `caCertificate` adds trust only to the plugin's HTTP client (ADR-133); no JVM-wide trust store change.
- Test material: certificates made at test time by the JDK `keytool` in a temporary folder; no key or certificate in git (ADR-147).
- Local HTTPS: the key file of the `openssl` steps is created with mode `0600` (ADR-061 rule, same as the launcher key); the broker refuses bind-mounted keys with group or other access (existing rule).
- Supply chain: the new libraries are test scope, Apache-2.0, checked by the CI advisory scan of the Java libraries; no copy in a distributed artefact.
- Plain HTTP on loopback carries the token in clear (accepted, existing); the README says so in one line.

## Risks and open technical checks

- Camel 4 line for Spring Boot 3.x: the starter moved to Spring Boot 4 and JDK 21 from Camel 4.19 (release notes), so the example and fixtures use the last Spring Boot 3 line; the plugin itself is unaffected (it reads bytecode, Java 17). Users on Spring Boot 4 with Camel 4.19+ are analysed the same way (assumption to verify on a fixture).
- JDK path validation of a self-signed certificate used as trust entry: the JDK may need `basicConstraints CA:TRUE` on the leaf. Decision: the usage steps create the certificate with `CA:TRUE` and the test records both cases; the launcher certificate (no CA flag) is trusted by the plugin only if the test shows it is accepted (ADR-146). If the JDK refuses the non-CA leaf, the launcher certificate stays as it is and the usage text uses the `openssl` certificate; a product change (a leaf trust mode) would need a new business decision.
- `localhost` may resolve to `::1` first on some systems while `serve` listens on `127.0.0.1`: the JDK client does not fall back to the next address in every case; the usage text gives `https://127.0.0.1:<port>` as the fallback (the certificate names both).
- Response types of HttpClient 5 and Camel calls are not recorded (ADR-144, ADR-143): breaking changes of a response field used by a consumer are not detected for these calls. To be confirmed by the Product Manager against REQ-120 wording (see Future work of the architect's report).
- Retrofit 2.x and 3.x: the annotation package is `retrofit2.http` in both; the fixture of 3.0.0 confirms the signatures (ADR-148).
- Scope: three libraries, a Camel example, README rewrite and seven usage documents in one version (business risk, batches at release).

## Deviations to record at build time

- Example folders are named `camel-producer` and `camel-consumer` (new) instead of extending `producer` and `consumer` (ADR-149).
- If `retrofit` 3.0.0 or the Camel BOM change the test classpath of `contract-analysis`, the fixture libraries may be replaced by stub annotation classes in test sources (fallback, ADR-148); record it in ADR-148.
