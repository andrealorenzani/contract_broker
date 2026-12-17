# Code: Maven and Gradle plugins

Design: [architecture of the plugin](architecture-plugin.md). Group id: `name.andrealorenzani.contractbroker`.

## Modules

| Module | Content |
|---|---|
| `contract-annotations` | `@ContractProvider(value, external)` and `@ContractServiceName(alias)` (on one class), without any dependency; analysed projects depend on it |
| `contract-core` | client definition records, findings, check modes, breaking-change rules (`ContractValidator`), external file reading and Swagger 2.0 conversion (`OpenApiReader`) |
| `contract-broker-client` | `BrokerClient` (JDK HTTP client) and the check of the broker URL (`BrokerAddress`) |
| `contract-analysis` | `ProjectAnalyzer`: endpoint definition (`EndpointExtractor`) and outgoing calls (package `clients`) |
| `contract-runner` | what both plugins do: `Settings`, `PublishRunner`, `VerifyRunner`, `BranchDetector`, `ExternalFile`, `SupportedProject`; no build tool types (`BuildLog`, `ContractFailure`) |
| `contract-maven-plugin` | goals `publish` (phase `package`) and `verify` (phase `test`) |
| `contract-gradle-plugin` | tasks `contractBrokerPublish` and `contractBrokerVerify`, extension `contractBroker` (shaded jar, tested on Gradle 8.11.1 and 9) |
| `contract-gradle-marker` | the POM that lets `plugins { id 'name.andrealorenzani.contractbroker' }` resolve the plugin |
| `contract-coverage` | the aggregated JaCoCo report of all modules (`report-aggregate`); not installed, not published. A new module with classes must be one of its dependencies |

## Using the plugin

```xml
<dependency>
  <groupId>name.andrealorenzani.contractbroker</groupId>
  <artifactId>contract-annotations</artifactId>
  <version>0.0.1</version>
</dependency>

<plugin>
  <groupId>name.andrealorenzani.contractbroker</groupId>
  <artifactId>contract-maven-plugin</artifactId>
  <version>0.0.1</version>
  <configuration>
    <brokerUrl>https://broker.example.com</brokerUrl>
    <environment>test</environment>
    <externalSwaggers>
      <payments>src/contracts/payments.yaml</payments>
    </externalSwaggers>
  </configuration>
  <executions>
    <execution>
      <goals>
        <goal>verify</goal>
        <goal>publish</goal>
      </goals>
    </execution>
  </executions>
</plugin>
```

| Setting | Property | Default |
|---|---|---|
| `brokerUrl` | `contractbroker.url` | required |
| `serviceName` | `contractbroker.serviceName` | artifact id |
| `environment` | `contractbroker.environment` | required by `verify` |
| `brokenContract`, `unannotatedCall`, `unresolvedCall`, `unreachableBroker` | `contractbroker.<name>` | `fail` (`warn`, `ignore`) |
| `publishBranch` | `contractbroker.publishBranch` | `main` |
| `publish` | `contractbroker.publish` | `true` |
| `currentBranch` | `contractbroker.branch` | read from `.git/HEAD` |
| `allowInsecureHttp` | `contractbroker.allowInsecureHttp` | ignored: plain HTTP is accepted, with a warning in the build log unless the host is loopback |
| `externalProviders` | none | empty |
| `externalSwaggers` (provider to file) | none | empty |
| `externalSwaggerDirectory` | `contractbroker.externalSwaggerDirectory` | none; a folder inside the project, each `.json`, `.yaml` or `.yml` file named after its provider; `externalSwaggers` wins over it |
| `undeclaredProvider` | `contractbroker.undeclaredProvider` | retired: ignored with a warning |
| `timeoutSeconds` | `contractbroker.timeoutSeconds` | 30 |
| `skip` | `contractbroker.skip` | `true`: every plugin is off until the build sets it to `false` (REQ-218); the example POMs do it in their properties |
| `caCertificate` | `contractbroker.caCertificate` or `CONTRACTBROKER_CA_CERTIFICATE` | none; PEM or DER files, comma separated, trusted besides the JDK's authorities, relative to the project (two while an authority is replaced) |

The team token comes from `-Dcontractbroker.token`, from a property of the Maven settings, or from the environment variable `CONTRACTBROKER_TOKEN`; a token written in a POM stops the build. Writes need it: `publish` fails without it, `verify` runs and warns that the results are not sent.

## Gradle

```groovy
plugins {
    id 'java'
    id 'name.andrealorenzani.contractbroker' version '<version>'
}
contractbroker {
    brokerUrl = 'https://broker.example.com'
    environment = 'test'
}
```

The marker and the plugin are in the Maven repository of the release zip and on Maven Central, so `pluginManagement.repositories` names `mavenCentral()` or that folder. The extension settings have the names of the Maven settings; their Gradle properties are in [usage](usage-plugin.md#gradle). The tasks need the compiled classes but are not part of `check` or `build`. The token comes from `contractbroker.token` (`-P` or the user's `gradle.properties`) or `CONTRACTBROKER_TOKEN`, is refused in a project's `gradle.properties`, and is never a task input. `GradleBuildIT` runs real builds with TestKit on the Gradle versions of the POM (`gradle.version`, `gradle.next.version`), downloading them on first use; most of them in process so that JaCoCo counts them. They run on the JDK of Maven. The POM splits them in two executions so that, on JDK 24 or later, the tests of `gradle.version` run on the JDK 21 of `CONTRACTBROKER_TEST_JDK21_HOME` while those tagged `gradle-next` (`gradle.next.version`) stay on Maven's JDK ([requirements](code.md#requirements-to-build-and-test)).

## Kotlin

Kotlin classes are read from bytecode like Java ones (`analysis/Kotlin.java`): a `suspend` function returns the type argument of its `Continuation`, `Unit` is no body, `Flow<T>` is an array, `?` types (compiler `Nullable` annotations) are optional. No Kotlin library is needed by the analysis. The test fixture is `src/fixtures/kotlin/Books.kt`.

## Packaged libraries and Spring Boot 4

The plugin jar holds its libraries under `name.andrealorenzani.contractbroker.shaded` (maven-shade, `slf4j-api` left to Maven). A string constant that names a relocated package is rewritten too: the Jackson annotation package in `SchemaBuilder` is joined at run time for this reason. `ShadedJarIT` runs after `package`. A fixture compiled against `target/boot4` (copied by `maven-dependency-plugin`) checks Spring Boot 4 and Jackson 3.

## Severity

`@ContractProvider` has `severity` (`WARNING`, `HIGH` by default, `CRITICAL`). The nearest annotation gives it together with the name (`clients/Provider.java`); a call named by an annotation always carries it, other calls carry none and count as `HIGH` in the broker.

## Registration

`verify` and `publish` first register the service (with the alias, if any) to the team of the token; `verify` does it only when a token is set. A refusal (the service belongs to another team) fails the build before anything else is written.

## Aliases

`publish` sends the alias of `@ContractServiceName` (or none, which removes it) after the endpoints and before the calls. `verify` also checks the consumers that call the service by this alias.

## What verify checks

1. Calls that cannot be read and calls without a provider name.
2. The calls of each consumer of this service (the version in the environment) against the endpoints of this build.
3. Each call of this build against the provider's definition in the environment or, for an external provider, against its API file. A provider with no definition in the broker is external whether it is declared or not: the build does not fail for it, and the output names each one that is not validated.
   - a file declared in `externalSwaggers` or found in `externalSwaggerDirectory` is read from the project (and converted, as `publish` does). It wins over a file stored in the broker, so the first build of a new version is validated too. It is checked before the broker is contacted, hence also when the broker cannot be reached;
   - otherwise the file stored in the broker for this service and version is used; without one the call is not validated.

A folder that is absolute, leaves the project (also through a link), does not exist or holds two files for one provider fails the goal (`ExternalFolder`). A declared file that cannot be read or converted is a finding of the `brokenContract` check (`fail` by default) for each call to that provider; the stored file is not used instead. `publish` always fails on such a file. Only files of providers that the build calls are read by `verify`.

## How the analysis works

- Classes are read with ASM; no class of the project is loaded.
- `clients.Interpreter` evaluates each method on symbolic values (constants, texts with unknown parts, builder objects) over all branches, following helper methods of the project up to three levels. `Injection` models what Spring injects: `@Value`, `@Bean`, `@Qualifier`, `@Primary`, configuration properties, fields set by constructors.
- One model per library (`RestTemplateModel`, `FluentModel` for RestClient and WebClient, `OkHttpModel`, `HttpClient5Model`, `RetrofitModel`, `CamelModel` with `CamelRest`, `UriModel`, `JdkModel`); OpenFeign and `@HttpExchange` interfaces are read from their annotations (`InterfaceClients`).
- `UrlResolver` turns a URL into a path template and parameters, or gives the reason it cannot; nothing is guessed.
- Configuration comes from `application*.properties|yml` of the build output; active profiles override the base files.
- Endpoint definitions are OpenAPI 3.0.3. `x-open-query` and `x-open-headers` mark operations that accept any query parameter or header.

## Limits of the analysis

- A value computed at run time inside a path is accepted as a path variable only when it fills a segment (or is a number or a UUID); otherwise the call is unresolved.
- A method that builds a client or URL beyond three helper levels is not followed.
- OkHttp request bodies and responses are not typed; the responses of HttpClient 5 and Camel calls are typed only where the code parses them with Jackson or Camel ([libraries](code-libraries.md#response-types-of-httpclient-5-and-camel)).
- Meta-annotations on controllers and mappings are not followed; `@FeignClient` and other client interfaces must be in the project itself.

## Comparison rules

Path variables are compared by position. A consumer type must fit the provider type for what it sends (and the reverse for what it reads); `integer` fits `number`, `int64` does not fit `int32`; unknown types are accepted. Standard HTTP headers, and headers of the provider's security schemes, need no declaration. A trailing slash is ignored. A base path of the `servers` of a document may be part of the called path.
