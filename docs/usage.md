# Usage

How to run the broker, sign in, publish the contracts of a Spring Boot project and read the interaction map. The short steps are in the [README](../README.md#usage); each step links to the document below that holds every detail.

| Document | What it holds |
|---|---|
| [Database](usage-database.md) | MySQL with Docker, the other database engines, a database on another machine |
| [Broker](usage-broker.md) | the minimal start, every option, the certificate command, HTTPS and certificates, plain HTTP, the double-click start, the container |
| [Configuration](usage-configuration.md) | the first sign-in, accounts and roles, the configuration page, teams and tokens, the command line, the API from scripts |
| [Maven plugin](usage-plugin.md) | the POM, the goals, the token, the CA file, the settings, the switches that skip the goals |
| [Decoration](usage-decoration.md) | the HTTP clients: Spring, OpenFeign, Apache Camel, Apache HttpClient 5, Retrofit; aliases, external providers, path parameters |
| [Pages](usage-ui.md) | the web pages, the interaction map and faults, outages and history |
| [Known limitations](usage-limitations.md) | what the broker, the plugin and the analysis do not do yet |
| [Upgrading and latest changes](usage-upgrade.md) | the notes for upgrading, and the latest changes |
| [Local stack](usage-local-stack.md) | the broker, MySQL and a certificate for local use, with Docker Compose (`deploy/local-stack`) |
| [Contract tests in CI](usage-ci-release.md) | the contract plugins only on the release branch, with the switch and CI examples |
| [MCP endpoint](usage-mcp.md) | what the MCP endpoint provides, the token of each write, how a client connects |
| [API](usage-api.md) | the REST API the broker exposes, route by route, with the rule of reads and writes |
| [Example](../example/README.md) | two Spring Boot services and two Apache Camel services |

The full history of changes is in the [changelog](changelog.md).
