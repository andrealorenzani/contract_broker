# Business: broker

The broker is the shared store of contracts. It is a Rust web service in the repository root, backed by PostgreSQL.

## What it keeps

- **Endpoint definitions**: the OpenAPI/Swagger document of the endpoints each service exposes, per version.
- **Client definitions**: the calls each service makes to providers, per version (details in the plugin sub-document).
- **Deployments**: which version of each service is deployed to each environment. Environment names are free text, for example `test` or `prod`.
- **External API files**: definitions attached by a team for an external provider that publishes none itself, kept per consuming service, version and provider.
- **Verification results**: the outcome of each check run by the plugin (see the verification sub-document).

## Who uses it

- The **Maven plugin** publishes definitions and results, and downloads the definitions it needs at test time.
- **Pipelines** record deployments through the REST API.
- **Team members** read the web page, and call the REST API read-only.

## Requirements

- REQ-001 (implemented): The broker stores the OpenAPI/Swagger definition of the endpoints of each service, per version.
- REQ-002 (implemented): The broker stores the client definition of each service, per version, with the call details listed in the plugin sub-document (REQ-013).
- REQ-003 (implemented): The broker records which version of each service is deployed to each environment. One version can be deployed to several environments; a new deployment replaces the previous one in the same environment.
- REQ-004 (implemented): Every write (publish a definition, record a deployment, attach an external Swagger file, store a verification result) requires a bearer token of a team (REQ-030) that covers the service written to (REQ-031). A missing, wrong or out-of-scope token is refused. Reads need no token.
- REQ-005 (implemented): All data is stored in PostgreSQL and survives a restart of the broker.
- REQ-006 (implemented): The REST API lists services, versions, endpoint definitions, client definitions, deployments per environment and verification results.
- REQ-007 (implemented): A read-only web page shows the services, their versions, who calls whom, the deployments per environment and the verification results.
- REQ-008 (implemented): Publishing again the same service and version replaces the definitions of that version (the last publish wins). The broker keeps the time of each publish.
- REQ-009 (implemented): A team can attach to the broker, for a consuming service, a version and an external provider, the API definition of that provider. The accepted formats are OpenAPI 3.x and Swagger 2.0; a Swagger 2.0 file is converted automatically, and the conversion may change types or names. The attached file belongs to the consuming service: it is stored per consuming service, version and provider, and it validates that service's calls to that provider, unless the service's POM declares its own file for that provider, which then wins (REQ-019).
- REQ-030 (implemented): A broker administrator creates one write token per team and lists the services that team may write for. The administrator can revoke a token; a revoked token is refused at once.
- REQ-031 (implemented): A write token covers only the services listed for its team. A write for any other service is refused, whatever the kind of write.

## Security

- Writes need a bearer token; reads are open to everyone who can reach the broker.
- Write tokens are per team, created and revoked by a broker administrator, and limited to the team's services (REQ-030, REQ-031). There is no shared write token.
- Tokens are never stored in the clear by the broker (assumption, to be confirmed by the Architect).
- Logins for the administrators themselves are not part of 0.0.1 (assumption: administration is done by the operators of the broker).

## Known limitations (expected)

- A leaked team token can write for that team's services until an administrator revokes it.
- Last publish wins (REQ-008): a re-published version can change without a new version number.
