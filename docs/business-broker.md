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
- REQ-041 (implemented): The broker ships a Dockerfile that builds a container image running `contract_broker serve`. The image takes all its settings from environment variables and holds no credentials. The operator mounts the TLS certificate and its private key into the container; without them the container stops at start-up (REQ-147). The container serves HTTPS only; its loopback plain listener is not reachable from outside the container (REQ-044, REQ-145).
- REQ-042 (implemented): For each version tag, the release pipeline publishes the image to the GitHub Container Registry, tagged with the version number, and with `latest` for the newest release. Registry choice: GitHub Container Registry, because it uses the repository's own access and needs no extra account. The pipeline is checked by a test that reads the workflow file; the real push is confirmed only by the first version tag after this release.
- REQ-043 (implemented): The broker serves HTTPS on every address it listens on that is not loopback, with the certificate and key the operator gives it or the ones made by REQ-146. Every machine that reaches such an address gets every route over HTTPS: the web interface, sign-in, every REST and MCP call, token calls and reads. The broker never serves a machine on another host over plain HTTP (REQ-044, REQ-145).
- REQ-044 (implemented): Plain HTTP is served only on the loopback address `127.0.0.1`, on a port the operator sets, and only to peers on the same machine; it is off by default, and the operator switches it on with that port (REQ-051); to them it serves every route: the web interface, sign-in, token calls and reads. A plain connection from another machine is refused. The former plain HTTP address for other machines is removed (REQ-147). The broker starts only with a certificate and its key (REQ-147) and does not generate a certificate on start: the explicit command of REQ-146 and the double-click launcher (REQ-046) do. No option opens plain HTTP to other machines.
- REQ-045 (implemented): Passwords, session cookies and write tokens are sent over HTTPS from any machine, and over plain HTTP only on the same machine, on loopback, and only while the operator has switched that listener on (REQ-044). The broker never accepts them in clear from another machine. Session cookies are always marked Secure. The Maven plugin accepts a plain `http://` broker URL only to `127.0.0.1` (REQ-015). The double-click launcher (REQ-046) uses HTTPS on loopback, as before.
- REQ-072 (implemented): Services are registered by the registration call, not granted. The team token calls the broker to register a service by its name, with an optional alias. The Maven plugin makes this call first in the verify and publish phases, so the first build of a new service registers it to the team of the token. A registered service belongs to that team. Registering a service the team already owns changes nothing; a service owned by another team is refused. A name or alias already held by another team is refused (REQ-053 keeps aliases unique). Any other write (publish, deployment, Swagger file, verification result, fault) naming a service not in the broker is refused as not found. No grant is needed.
- REQ-081 (implemented): A writer or an administrator removes a team (REQ-030, REQ-036). Removing a team removes the services registered to it, with everything stored for them (definitions, deployments, verification results, faulty marks and notifications), and its write token is revoked at once. A later verify or publish with another team's token registers those services anew (REQ-072), so the team that takes them over restores them with its own build. The removed team's name is not reused and its services' aliases are free again (assumption). The outage and broken-contract histories (REQ-069, REQ-070) are kept (assumption). The removal is also a command-line command (REQ-050).
- REQ-082 (implemented): An administrator assigns a service to another team, on the configuration page and by a command-line command (REQ-050). The service keeps its definitions, deployments, verification results, faulty state and history; from then on the new team's token writes it and the former team's token is refused for it (REQ-031). A writer cannot reassign a service. The reassignment is not written to the outage or broken-contract history (assumption).

- REQ-145 (implemented): Every connection that leaves the machine is encrypted. The web interface, sign-in, the REST API and MCP, token calls and reads, and every call of the Maven plugin, the decorations and the examples to a broker on another machine use HTTPS; no remote plain connection is accepted. The one accepted exception is plain HTTP on the same machine, on the loopback address `127.0.0.1` (REQ-044, REQ-123), stated as a risk on the project page (REQ-138) and in the README.
- REQ-146 (implemented): The broker creates a local certificate set on request, with the `certificate` command of its command line: a certificate authority (CA) and a server certificate with its private key, signed by that CA. The CA certificate is self-signed and marked as a certificate authority. The server certificate is not a CA; it names `localhost` and `127.0.0.1` and any other name or IP address the operator gives. The information it needs: those names and addresses (at least one; default `localhost` and `127.0.0.1`), the validity in days (default 365, assumption), and the output paths (default in the broker's settings folder). The broker serves the server certificate and its key (REQ-147); browsers, clients and the plugin trust the CA certificate, given as `caCertificate` (REQ-105). The command prints the path of the CA certificate. The private key files are readable by their owner only. Existing files are not overwritten unless the command is told so. Browsers warn until the CA certificate is trusted: it is not issued by a trusted authority.
- REQ-147 (implemented): The broker starts only with a certificate and its key. Without them it stops at start-up with a message that names the missing files and the command of REQ-146. A plain HTTP address setting left from an earlier version stops the start with a message unless it is a loopback address (`127.0.0.1`, REQ-044), in which case it is the loopback listener; any other value must be removed. The double-click launcher is the only start that makes its own certificate (REQ-046).

## Security

- Writes need a team write token. The token identifies the team and covers the services registered to it (REQ-030, REQ-031, REQ-072). A token that is not registered is refused.
- REST and MCP reads are open to everyone who reaches the broker over HTTPS, and to the same machine over the loopback plain HTTP listener, when the operator has switched it on (REQ-006, REQ-044, REQ-058, REQ-059). Only writes need a token (user decision, Q1). The web page needs a signed-in account (see [accounts and roles](business-access.md)).
- The web interface and sign-in run over HTTPS from every machine, and over plain HTTP only from the same machine on `127.0.0.1`, when the operator has switched that listener on (off by default; the accepted loopback exception, REQ-043 to REQ-045). A plain connection from another machine is refused. The double-click launcher serves HTTPS on loopback with a certificate it generates (REQ-046); the browser warns and the user accepts it.
- Write tokens and passwords travel over HTTPS from any machine; over plain HTTP only on `127.0.0.1`, the accepted loopback exception, off by default (REQ-045, REQ-123). The Maven plugin accepts `http://` only to `127.0.0.1` and stops the build otherwise (REQ-015).
- Tokens are never stored in the clear by the broker (assumption, to be confirmed by the Architect).
- Set-up and administration routes are reached from other machines over HTTPS only; the 0.4.0 remote plain HTTP address is removed (REQ-044, REQ-147).

## Known limitations (expected)

- A leaked team token can write for that team's services until a writer or an administrator revokes it.
- Removing a team deletes its services from the broker and the map; they come back only when a build of the team that takes them over registers them again (REQ-081, 0.4.0, user decision).
- A token or password sent over plain HTTP on `127.0.0.1`, when the loopback listener is switched on, can be read by other programs on that same machine (REQ-045, accepted exception, user decision at 0.6.1).
- Reads need no token, so any machine that reaches the broker over HTTPS can read every contract (0.4.0, user decision Q1, kept).
- The broker does not start without a certificate and key (REQ-147); its only plain HTTP listener is the loopback one on `127.0.0.1`, off by default and not encrypted when the operator switches it on (REQ-044, user answer).

## Requirements (1.1.0)

- REQ-177 (implemented): The container image build receives everything the image needs: the splash picture, the changelog and the release notes of each release folder (`releases/*/RELEASE_NOTES.md`). The build context does not exclude them. Accepted when a test reads the Docker ignore file and the Dockerfile and finds each of these paths included.

## Decisions (1.1.0)

- The release-process items (the order of the release clean-up and of the tag) are changes to the development process, not product requirements; they are not part of this version (MINOR).
- Last publish wins (REQ-008): a re-published version can change without a new version number.
- The certificate is self-signed by the local authority of REQ-146 (no trusted authority); it expires after its validity (365 days by default), and the broker then stops at start-up until a new one is made. A renewed certificate takes effect after a restart.
- A deployment behind a reverse proxy is supported only when the broker serves HTTPS itself, or when the proxy and the broker share a machine (REQ-044).
- The double-click launcher's certificate is not issued by a trusted authority: each browser shows a warning that the operator accepts once (REQ-046). It is for the local machine only.

## Requirements (1.2.0)

- REQ-191 (implemented): The REST API lists of REQ-006 (services, versions, endpoint and client definitions, deployments, verification results) accept a page number and a page size, and state the total number of items. Without them the response is the full list, as before, so existing API clients do not change. The page size is at most 500, and 100 when only the page number is given (assumption). Accepted when a list of 250 items without paging returns all 250, page 3 with size 100 returns 50, page 4 returns none, and each paged answer states the total of 250.
