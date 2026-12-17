# Business: Maven plugin

The plugin is a Maven plugin in `java/`. It is added to a Spring Boot 3.x project and works in two moments of the build: after the build it publishes the project's contracts; at test time it checks them (see the verification sub-document).

## Scope of analysis

- Only Spring Boot 3.x (or later) projects are analysed. For any other project the plugin stops with a clear message (assumption: stated by the user, no fallback). From 0.5.0, Apache Camel 4 routes in such a project are analysed too, and the HTTP calls of Apache HttpClient 5 and Retrofit (see [Apache Camel and more HTTP libraries](business-camel.md)).
- Analysis is static: the code and its configuration are read; the application is not started.

## Requirements

- REQ-010 (implemented): After the build, the plugin analyses the built project and publishes to the broker, under the project's service name and version, its client definition (outgoing calls) and its endpoint definition (exposed endpoints).
- REQ-011 (implemented): The endpoint definition is an OpenAPI document generated statically by the plugin from the project's code.
- REQ-012 (implemented): The plugin finds the outgoing REST calls made with RestTemplate, RestClient, WebClient, OkHttp, OpenFeign clients and Spring `@HttpExchange` interfaces. It follows the clients set up in configuration classes and in application properties or YAML (for example base URLs), so that it knows which endpoints are called and which parameters are passed.
- REQ-013 (implemented): For each outgoing call the plugin records the target provider, the HTTP method, the path, the path and query parameters, the headers, the request body, and the response fields and types the client deserialises.
- REQ-014 (implemented): The target provider of a call is named with `@ContractProvider("name")`, placed on a client class, a client method, a Feign or `@HttpExchange` interface, or the `@Bean` that builds the HTTP client. When several apply, the nearest one wins.
- REQ-015 (implemented): The plugin is configured in the POM: broker URL, service name, environment, the modes of the checks (REQ-024), the external Swagger files (`externalSwaggers`), and the branch and publication switch (REQ-016). The team's write token (REQ-030) is read from the environment variable `CONTRACTBROKER_TOKEN` or from the property `contractbroker.token`, and is never written in the POM. The branch is read from `contractbroker.branch`, or else from `.git/HEAD`. The broker URL must start with `https://`, except a plain `http://` URL to `127.0.0.1`, the accepted local exception (REQ-044, REQ-145): any other plain `http://` URL stops the build with a message that names the rule. For the loopback exception the build log says once that the token is sent in clear on this machine; the exception works only when the broker's loopback listener is switched on, which is off by default (REQ-044). The CA certificate made by REQ-146 is trusted through `caCertificate` (REQ-105), which takes a list of authority files (REQ-154). The property `contractbroker.allowInsecureHttp` is removed: when it is set, the build warns that it has no effect.
- REQ-016 (implemented): By default the plugin publishes only from builds of the main branch. The branch and the on/off switch are configurable (decision by the Product Manager; see below).
- REQ-017 (implemented): For any project that uses neither Spring Boot 3.x or later nor Apache Camel 4, the plugin stops the build with a clear message; a project with Apache Camel 3 and no Camel 4 is refused too (REQ-130).
- REQ-032 (implemented): The plugin publishes the Maven project version as it is, including a `-SNAPSHOT` suffix. Rebuilding the same version replaces the definitions already published for it (REQ-008).
- REQ-068 (implemented): The plugin publishes the severity of each provider call (`@ContractProvider` severity, REQ-067) with its client definition (REQ-013). A client definition published before 0.3.0 counts as `HIGH`, the default (assumption).
- REQ-218 (implemented): Every contract plugin is disabled by default: the Maven plugin, the Gradle plugin, and the Flutter and Android Gradle plugins of the mobile apps (REQ-197). A build publishes nothing and checks nothing unless it enables that plugin with its own parameter (for Maven, the existing `contractbroker.skip` switch set to `false`; the architect names the others). The example POMs and build files enable their plugins in their own files, so that the commands of the examples run the checks as written; this supersedes the skip part of REQ-080. Accepted when a build with no parameter runs no contract goal of any of the four plugins, a build with its parameter runs them, and the example projects run the checks without a command-line parameter.

## Decisions

- Publication from the main branch only is the default, so that feature branches do not overwrite what other teams see. It can be changed in the POM.
- Disabled by default for every contract plugin, Maven, Gradle, Flutter and Android Gradle (REQ-218, 2.1.0; owner's decision): a team that does not enable a plugin locally runs no contract testing on every build; the CI guide enables it for the release branch only (REQ-221).
- Calls whose target or parameters cannot be read statically are reported as unresolved (verification sub-document), not guessed.

## Out of scope for the plugin in 0.0.1

- Other build tools (Gradle) and other frameworks than Spring Boot 3.x.
- HTTP libraries beyond the six listed above.
