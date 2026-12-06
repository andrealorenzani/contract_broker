# Business: broker

The broker is the shared store of contracts. It is a Rust web service in the repository root, backed by the database the operator chooses (REQ-062).

## What it keeps

- **Endpoint definitions**: the OpenAPI/Swagger document of the endpoints each service exposes, per version.
- **Client definitions**: the calls each service makes to providers, per version (details in the plugin sub-document).
- **Deployments**: which version of each service is deployed to each environment. Environment names are free text, for example `test` or `prod`.
- **External API files**: definitions attached by a team for an external provider that publishes none itself, kept per consuming service, version and provider.
- **Verification results**: the outcome of each check run by the plugin (see the verification sub-document).
- **Teams and their services** (0.4.0): each service belongs to the team whose token first registered it (REQ-072).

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
- REQ-030 (implemented): A writer or an administrator (REQ-036) creates a team on the configuration page and issues its write token; each team has one write token, shown once. The token identifies the team. The same role can revoke or replace a token; a revoked token is refused at once. There are no service grants: the services of a team are the ones registered to it (REQ-072).
- REQ-031 (implemented): A write token writes only the services its team owns, that is the services registered to the team (REQ-072). A write for a service of another team is refused, whatever the kind of write. A write for a service not yet in the broker is refused as not found: a service is created only by the registration call that the Maven plugin makes first in the verify and publish phases (REQ-072).
- REQ-041 (implemented): The broker ships a Dockerfile that builds a container image running `contract_broker serve`. The image takes all its settings from environment variables and holds no credentials. The operator mounts the TLS certificate and its private key into the container to serve the web interface over HTTPS (REQ-043); without them the container serves token calls and reads over plain HTTP (REQ-044), and the web interface is reachable only from loopback inside the container.
- REQ-042 (implemented): For each version tag, the release pipeline publishes the image to the GitHub Container Registry, tagged with the version number, and with `latest` for the newest release. Registry choice: GitHub Container Registry, because it uses the repository's own access and needs no extra account. The pipeline is checked by a test that reads the workflow file; the real push is confirmed only by the first version tag after this release.
- REQ-043 (implemented): The broker serves HTTPS itself. When the operator gives it a TLS certificate and its private key, the web interface, sign-in and every REST and MCP call are served over HTTPS to every machine that can reach the broker; a plain HTTP address given by the operator serves token calls and reads (REST and MCP) only (REQ-044).
- REQ-044 (implemented): Without a certificate and key, the broker listens in plain HTTP on every address the operator configures. On loopback it serves everything: the web interface, sign-in, token calls and reads. Any other machine gets only token calls and reads (REST and MCP, with no token for reads); the web interface, sign-in and the set-up and administration routes (accounts, teams, settings) are never served to it. With a certificate, plain HTTP is served only on the plain HTTP address the operator sets, for token calls and reads only. The broker never generates a self-signed certificate, except the double-click launcher (REQ-046); no option turns this rule off.
- REQ-045 (implemented): Passwords and session cookies are accepted only over HTTPS, or over plain HTTP from a loopback address; the broker never accepts them in clear from a non-loopback address. Sign-in and the web page are served over plain HTTP to loopback only (REQ-044). Write tokens are accepted over HTTP and over HTTPS alike (0.4.0 decision: the token alone secures publishing), so a token sent over plain HTTP travels in clear; the Maven plugin warns about it (REQ-015). Session cookies are always marked Secure. The double-click launcher (REQ-046) uses HTTPS on loopback, so sign-in does not depend on how a browser treats plain HTTP (Safari).
- REQ-072 (implemented): Services are registered by the registration call, not granted. The team token calls the broker to register a service by its name, with an optional alias. The Maven plugin makes this call first in the verify and publish phases, so the first build of a new service registers it to the team of the token. A registered service belongs to that team. Registering a service the team already owns changes nothing; a service owned by another team is refused. A name or alias already held by another team is refused (REQ-053 keeps aliases unique). Any other write (publish, deployment, Swagger file, verification result, fault) naming a service not in the broker is refused as not found. No grant is needed.
- REQ-081 (implemented): A writer or an administrator removes a team (REQ-030, REQ-036). Removing a team removes the services registered to it, with everything stored for them (definitions, deployments, verification results, faulty marks and notifications), and its write token is revoked at once. A later verify or publish with another team's token registers those services anew (REQ-072), so the team that takes them over restores them with its own build. The removed team's name is not reused and its services' aliases are free again (assumption). The outage and broken-contract histories (REQ-069, REQ-070) are kept (assumption). The removal is also a command-line command (REQ-050).
- REQ-082 (implemented): An administrator assigns a service to another team, on the configuration page and by a command-line command (REQ-050). The service keeps its definitions, deployments, verification results, faulty state and history; from then on the new team's token writes it and the former team's token is refused for it (REQ-031). A writer cannot reassign a service. The reassignment is not written to the outage or broken-contract history (assumption).

## Security

- Writes need a team write token. The token identifies the team and covers the services registered to it (REQ-030, REQ-031, REQ-072). A token that is not registered is refused.
- REST and MCP reads are open to everyone who can reach the broker, also over plain HTTP from other machines (REQ-006, REQ-044, REQ-058, REQ-059). Only writes need a token (user decision, Q1). The web page needs a signed-in account (see [accounts and roles](business-access.md)).
- The web interface and sign-in need HTTPS, or plain HTTP from a loopback address (REQ-043 to REQ-045). Other machines never reach them over plain HTTP. The double-click launcher serves HTTPS on loopback with a certificate it generates (REQ-046): the one self-signed certificate; the browser warns and the user accepts it.
- Write tokens are accepted over plain HTTP too (0.4.0 decision), so they can travel in clear on a network. The Maven plugin warns about a plain HTTP address (REQ-015, REQ-045).
- Tokens are never stored in the clear by the broker (assumption, to be confirmed by the Architect).
- Accepted departure at 0.4.0: a remote plain HTTP address refuses the set-up and administration routes too, not only the web page (REQ-044).

## Known limitations (expected)

- A leaked team token can write for that team's services until a writer or an administrator revokes it.
- Removing a team deletes its services from the broker and the map; they come back only when a build of the team that takes them over registers them again (REQ-081, 0.4.0, user decision).
- A token sent over plain HTTP can be read on the network by anyone who sees the traffic (0.4.0, accepted by the user).
- Reads over plain HTTP need no token, so any machine that can reach the broker over plain HTTP (no certificate, or the plain HTTP address) can read every contract (0.4.0, user decision).
- Without a certificate, the broker listens in plain HTTP on every configured address. The web page and sign-in are then kept off other machines only by serving them on loopback; they are not encrypted (REQ-044, user answer).
- Last publish wins (REQ-008): a re-published version can change without a new version number.
- The operator provides the certificate (no automatic issuance); a renewed certificate takes effect after a restart.
- A deployment behind a reverse proxy is supported only when the broker serves HTTPS itself, or when the proxy and the broker share a machine (REQ-044).
- The double-click launcher's certificate is not issued by a trusted authority: each browser shows a warning that the operator accepts once (REQ-046). It is for the local machine only.
