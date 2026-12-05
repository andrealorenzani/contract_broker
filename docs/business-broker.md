# Business: broker

The broker is the shared store of contracts. It is a Rust web service in the repository root, backed by the database the operator chooses (REQ-062).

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
- REQ-005 (implemented): All data is stored in the database the operator chooses (REQ-062) and survives a restart of the broker, except in the in-memory store (REQ-064). Versions 0.0.1 to 0.2.0 used PostgreSQL only.
- REQ-006 (implemented): The REST API lists services, versions, endpoint definitions, client definitions, deployments per environment and verification results.
- REQ-007 (implemented): A read-only web page shows the services, their versions, who calls whom, the deployments per environment and the verification results. From 0.1.0 the page is shown only after sign-in with an account of role reader, writer or admin; the REST API stays open (REQ-006).
- REQ-008 (implemented): Publishing again the same service and version replaces the definitions of that version (the last publish wins). The broker keeps the time of each publish.
- REQ-009 (implemented): A team can attach to the broker, for a consuming service, a version and an external provider, the API definition of that provider. The accepted formats are OpenAPI 3.x and Swagger 2.0; a Swagger 2.0 file is converted automatically, and the conversion may change types or names. The attached file belongs to the consuming service: it is stored per consuming service, version and provider, and it validates that service's calls to that provider, unless the service's POM declares its own file for that provider, which then wins (REQ-019).
- REQ-030 (implemented): A writer or an administrator (REQ-036) creates, on the configuration page (REQ-039), one write token per team and lists the services that team may write for. The token is shown once. The same role can revoke a token; a revoked token is refused at once.
- REQ-031 (implemented): A write token covers only the services listed for its team. A write for any other service is refused, whatever the kind of write.
- REQ-041 (implemented): The broker ships a Dockerfile that builds a container image running `contract_broker serve`. The image takes all its settings from environment variables and holds no credentials. The operator mounts the TLS certificate and its private key into the container (REQ-043); without them the container does not start on its network address (REQ-044).
- REQ-042 (implemented): For each version tag, the release pipeline publishes the image to the GitHub Container Registry, tagged with the version number, and with `latest` for the newest release. Registry choice: GitHub Container Registry, because it uses the repository's own access and needs no extra account. The pipeline is checked by a test that reads the workflow file; the real push is confirmed only by the first version tag after this release.
- REQ-043 (implemented): The broker serves HTTPS itself. When the operator gives it a TLS certificate and its private key, every page and every REST call is served over HTTPS only; nothing is served over plain HTTP on that address.
- REQ-044 (implemented): Without a certificate and key, the broker serves plain HTTP on a loopback address only (local use, or a reverse proxy on the same machine). It refuses to start on any other address until a certificate and key are given. It never generates a self-signed certificate, except the double-click launcher (REQ-046), which serves HTTPS on loopback only with a certificate generated on the operator's machine; no option turns the broker's rule off.
- REQ-045 (implemented): Credentials are never sent in clear. Passwords, write tokens and session cookies are accepted by the broker only over HTTPS, or on the plain HTTP listener of a loopback address (REQ-044). The double-click launcher (REQ-046) uses HTTPS on loopback, so sign-in does not depend on how a browser treats plain HTTP (Safari). Session cookies are always marked Secure. The one exception is the Maven plugin's opt-in to plain HTTP for a remote broker (REQ-015), which is the user's own choice; the broker itself never accepts a credential in clear from a non-loopback address.

## Security

- Writes need a bearer token. REST reads are open to everyone who can reach the broker; from 0.1.0 the web page needs a signed-in account.
- From 0.1.0 the broker serves HTTPS itself when the operator gives it a certificate and key, and credentials never travel in clear (REQ-043 to REQ-045). Without them, plain HTTP exists only on a loopback address. The one self-signed certificate is made by the double-click launcher (REQ-046) for its loopback address; the browser warns about it and the user accepts it. The Maven plugin alone may send its token over plain HTTP, and only when the user opts in (REQ-015).
- Write tokens are per team, created and revoked by a writer or an administrator on the configuration page (from 0.1.0), and limited to the team's services (REQ-030, REQ-031). There is no shared write token.
- Tokens are never stored in the clear by the broker (assumption, to be confirmed by the Architect).
- From 0.1.0, people sign in with accounts and roles on the configuration page (see [accounts and roles](business-access.md) and [configuration page](business-ui.md)).

## Known limitations (expected)

- A leaked team token can write for that team's services until a writer or an administrator revokes it.
- Last publish wins (REQ-008): a re-published version can change without a new version number.
- The operator provides the certificate (no automatic issuance); a renewed certificate takes effect after a restart.
- A deployment behind a reverse proxy is supported only when the broker serves HTTPS itself, or when the proxy and the broker share a machine (REQ-044).
- The double-click launcher's certificate is not issued by a trusted authority: each browser shows a warning that the operator accepts once (REQ-046). It is for the local machine only.
