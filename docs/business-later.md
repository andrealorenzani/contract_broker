# Business: left for later

Roadmap items that are not in version 0.4.1. Each one needs either an owner decision, an outside account or service, another operating system or hardware, or it is new scope that is not yet asked for. They stay in the roadmap.

## Needs an owner decision

- Deleting one service, or moving a service by a writer, and whether a service may be moved to the team that already owns it (the rule is open).
- Favicon for the web pages (the icon design).
- Map folding and larger-team layout for crowded maps (not requested yet).
- Retention and deletion rules: of the archive of a removed team, of the verification runs, of the audit history, and of the Cassandra core partition.
- DynamoDB billing mode (the owner's cost).
- Which rule keeps the backfill of former grants on the key-value engines (byte order or lowest id).
- Protection for calls over plain HTTP: keep the accepted risk or require TLS for team tokens.
- Custom roles; sign-in for REST reads (the user kept reads open).
- A stricter alias rule (changes which aliases are accepted).
- Per-client request limit (a shared address would be limited for all its users).
- Deleting accounts.
- Pagination of the REST list responses and of the user and team lists (changes the API).
- Declaring an outage through MCP (a new write surface).
- Fault notifications beyond direct callers; faults affecting verification or deployments.
- Outage reports by monitoring tools (a new token scope).
- Bulk declaration of external providers; the stricter defaults for them.
- Verification that reads only declared files; external providers without a declared file (changes results).
- Comparing path parameters by name (changes results; for now the plugin documentation states the position rule).
- Enum values, nullability, cookies and non-JSON content in the breaking-change comparison (more findings, possibly failed builds).
- Two-factor sign-in (choice of method) and password complexity rules.

## Needs an external account or service

- Maven Central set-up and the first publication (namespace, Central Portal token, signing key); the publishing job and the example job have never run.
- Container registries other than GitHub Container Registry (for example Docker Hub).
- Real AWS DynamoDB tests and the DynamoDB limits (100 actions per transaction, 400 KB name item) against AWS.
- Automatic certificate issuance (a certificate authority or ACME account); OCSP stapling (needs the authority's responses).
- Single sign-on (an external identity provider); e-mail confirmation of registration.
- Password check against breach lists (an external service).
- Signed and notarised macOS app and a signed Windows executable (certificates; Apple Developer membership).
- Confirmation of the first CI run after 0.1.1 (a run on GitHub, after the push).

## Needs another operating system or hardware

- Double-click start on each operating system (own packaging and checks).
- macOS and Windows executables built with the new database drivers; the check on a Mac (Finder, Gatekeeper steps).
- Safari and Chromium checks (Safari needs macOS).
- Multi-architecture container images (the other processor architectures cannot be verified here).
- Database password kept in the operating system secret store (different per system).
- Multi-node Cassandra cluster tests (resource-heavy; not reliable on one machine).
- Redis cluster support (its own key layout and client set-up).

## New scope, not asked for yet

- Gradle support; Spring Boot 2.x support; more HTTP libraries (Apache HttpClient, Retrofit); other protocols (gRPC, GraphQL, messaging); Kotlin projects.
- Swagger 2.0 conversion on the broker side.
- Editing contract definitions in the web page.
- Annotations used as meta-annotations, calls through interface dispatch, typed bodies of OkHttp and WebClient, list and map configuration properties, `@ConfigurationProperties` on `@Bean` methods.
- Shallow constant propagation deeper than 3 (first measure the unresolved calls on a real project); calls computed at runtime.
- Runtime or replay verification.
- Moving data between database engines.
- Automatic fault detection; fault notifications by e-mail or push.
- Cargo features per database engine (changes the shipped executables; the Architect decides later).

## Release steps, not versions

- Size and build time at each release (measured by the release step).
- Splitting the first version into batches (done in the roadmap tasks at release).
