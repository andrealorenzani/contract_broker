# Architecture: security

## Assets

- **Team write tokens**: allow writes for the services owned by one team (0.4.0: owned by registration, no grants).
- **Accounts and sessions** (0.1.0): password hashes, the roles, and the session cookies that act as a signed-in user.
- **Definitions and verification results**: contracts of the organisation's services; reads are open by design (business rule), so they are confidential only through the network.
- **Broker database**: holds the token and session hashes, the password hashes, the service owners and all definitions.
- **TLS private key** (0.1.0): the key file of the broker's certificate, on the host or in the mounted container directory; readable by the broker's user only.
- **Launcher key** (0.2.0): the key of the launcher's local certificate in the user's configuration folder, mode `0600` (ADR-083).
- **Settings file** (0.2.0): start-up settings and the database password, in the user's configuration folder.
- **Build machines**: run the plugin with the analysed project's bytecode and the token in the environment.

## Threat model (summary, STRIDE)

| Threat | Control |
|---|---|
| Spoofing: a stolen team token writes for the team's services | token limited to the owned services of the team (REQ-031, REQ-072); revocation at once (REQ-030); revocation checked on every request |
| Spoofing: a forged token or session | 256-bit random values; only SHA-256 hashes stored; lookup by hash |
| Spoofing: guessing a password | Argon2id (cost per attempt, about 50 to 100 ms per try on the reference server); at most 4 hashes at a time; sign-in lock after 5 failed attempts in 10 minutes, for 15 minutes (0.4.1) |
| Spoofing: an account name is probed | sign-in gives the same 401 for unknown, wrong and disabled; a dummy hash equalises the time (registration still reveals a taken name, 409) |
| Spoofing: session fixation | a new session on each sign-in; the old one is deleted |
| Spoofing: a fake broker answers the client | HTTPS with a certificate the client trusts (the browser, the JDK trust store of the plugin); the broker starts only with a certificate and key (REQ-147); the launcher and the command `certificate` make one (ADR-082, ADR-083, ADR-173); the user accepts a self-signed one once in the browser |
| Tampering: a downgrade of the transport | TLS 1.3 only (ADR-059); no start without a certificate (ADR-170); plain HTTP only on the loopback listener, from this machine (ADR-169, ADR-171); HSTS on the main listener |
| Tampering: SQL injection through names or documents | parameterised queries only; names validated by `model` and `account` before the store |
| Tampering: a malicious OpenAPI or client document | size limit (default 10 MiB); strict JSON parsing with serde (depth limit); structural checks; the plugin validates the documents it reads with `swagger-parser`; external files are refused above 10 MiB before parsing, YAML is read into generic trees only, and Swagger 2.0 is converted before the upload |
| Tampering: cross-site request forgery on the configuration page | `SameSite=Strict` cookie; JSON content type required on session routes (sign-in and registration included); `X-CSRF-Token` derived from the session; `Origin` host checked when sent (see [configuration page](architecture-config-page.md)) |
| Repudiation: who published, deployed, verified, changed what | `publications`, `deployments`, `verification_runs` record the token id; administration logs the acting account and the change |
| Information disclosure: token, password or session in logs, in POM, in the build output | tokens read from the environment or a property, never written to the POM or the log; logs carry no token, password, session and no document body; the plugin redacts the token in its errors |
| Information disclosure: passwords, tokens and session cookies on the network | HTTPS on the main listener (ADR-170) and in the launcher (ADR-082); plain HTTP only on `127.0.0.1`, from this machine (ADR-169, ADR-171); `Secure` cookie always (ADR-062); the plugin and the decorations accept `http://` only to `127.0.0.1` (ADR-175) |
| Information disclosure: contracts read by unauthorised people | reads are open by business rule; the broker serves them over HTTPS when it has a certificate; restricting the network is the operator's responsibility (documented in the README at release) |
| Information disclosure: settings page shows secrets | the settings view has no database user, password, token or session |
| Information disclosure: database credentials | database URL from the environment; never logged |
| Denial of service: slow or many connections | TLS handshake timeout 10 s; 30 s to read request headers, also on idle kept-alive connections; HTTP/1.1 only; at most 1024 open connections (0.1.0); request timeout |
| Denial of service: large or many requests | body limit (10 MiB, 16 KiB for administration, 4 KiB for registration and sign-in) read after the check; pool limit; statement timeout; hashing limited to 4 at a time; password at most 1024 bytes; registration limit of 10 per hour per client address (0.4.1); no other rate limit (reverse proxy recommended) |
| Elevation: a team writes to another team's service | scope check on every write, in the same request as the token check |
| Elevation: an account gets rights of another role | rights decided only by `rights::allows`, checked by every handler; the role read from the database on each request; the last enabled administrator cannot be removed |
| Elevation: the initial password stays | the forced change blocks every other call until the password is changed; data pages redirect to `/config` |
| Elevation: a disabled account keeps its access | disabling deletes its sessions at once; the disabled flag is checked on each request |
| Elevation: web page injection | askama escaping; the page script builds text with `textContent`; CSP `default-src 'none'`, `script-src 'self'`; no inline script |
| Code execution from the analysed project | bytecode is read, never loaded or run; YAML parsed into generic trees (no object construction) |

## Controls in detail

- **Token format**: prefix `cbt_` plus 32 random bytes in base64url (`rand` from the operating-system RNG). The prefix lets secret scanners find leaks.
- **Session format** (0.1.0): prefix `cbs_` plus 32 random bytes; cookie `cb_session` with `HttpOnly`, `SameSite=Strict`, `Path=/` and always `Secure` (ADR-062); idle timeout 30 minutes, absolute 12 hours; the CSRF token is derived from the session token (base64url of SHA-256 over a fixed prefix and the session token), not stored; only the session's digest is stored.
- **Passwords** (0.1.0): Argon2id, default parameters of the `argon2` crate (19 MiB, 2 passes, 1 lane), 16-byte salt from the operating-system RNG; at least 12 characters, at most 1024 bytes; a new password differs from the current one and from the username; the initial `password` is changed at the first sign-in.
- **Transport** (0.6.1, [transport](architecture-transport.md), [listeners](architecture-listeners.md)): the main listener serves HTTPS only, TLS 1.3 only, on any address, and the broker does not start without a certificate and key (ADR-059, ADR-170). An optional plain listener serves every route only on `127.0.0.1` and closes connections from other machines (ADR-169, ADR-171). The key file must not be readable by group or others on Unix (ADR-061). The plugin and the decorations accept `http://` only to `127.0.0.1` (REQ-015, ADR-175); the property `contractbroker.allowInsecureHttp` is ignored.
- **Launcher HTTPS** (0.2.0, ADR-082, ADR-083): the no-command launcher serves TLS 1.3 only on loopback, with the settings certificate or a local self-signed one: ECDSA P-256, valid 365 days, names `127.0.0.1`, `::1` and `localhost` only, in no trust store, key file mode `0600`. The certificate is reused while more than 30 days remain. No HSTS in launcher responses.
- **Validation**: service, version, environment, team and provider names use one pattern each (letters, digits, `.`, `_`, `-`; length limits); every name starts with a letter or digit; usernames are lowercase `[a-z0-9._-]`, 3 to 64 characters; the path and the body must agree on names.
- **Secrets at rest**: no clear token, password or session in the database; database credentials only from the environment.
- **One active token per team**: a partial unique index refuses a second active token for the same team (ADR-036); a leaked token is limited to one team and is revoked at once.
- **Audit**: publications, verification runs, deployments and token revocations keep the time and the token id; administration changes are logged with the acting account.
- **Headers**: pages carry `Content-Security-Policy`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`; in `serve`'s HTTPS mode `Strict-Transport-Security: max-age=31536000`; `Cache-Control: no-store` on sign-in, configuration and data pages and on token and session responses.
- **Errors**: messages do not reveal whether a token exists beyond 401 versus 403; sign-in gives one message for every refusal.
- **Container** (0.1.0): no credential and no certificate or key in the image; non-root distroless runtime; configuration and the mounted certificate at run time only; the container stops without them (REQ-044).

## Supply chain

- Rust: `Cargo.lock` committed; dependencies from crates.io only; CI runs `cargo deny` (advisories and licences) on every build. 0.1.0 adds `argon2` (MIT OR Apache-2.0) and the TLS crates `tokio-rustls`, `rustls` (ring provider, Apache-2.0 OR ISC OR MIT), `ring` (Apache-2.0 AND ISC), `rustls-pki-types`, `hyper-util` (MIT); `rcgen` (MIT OR Apache-2.0) is a runtime crate from 0.2.0 (the launcher's local certificate). `rcgen` (MIT OR Apache-2.0) and `x509-parser` (MIT OR Apache-2.0) serve the certificate command (0.6.1).
- Container: base images `rust:1-bookworm` and `gcr.io/distroless/cc-debian12:nonroot`, pinned by tag (digest pinning later, roadmap).
- Java: exact versions in the POMs; dependencies from Maven Central only; no shading. CI runs `osv-scanner` on the resolved Maven dependencies (CycloneDX list built from the POMs).
- GitHub Actions: pinned by commit hash (already in `build.yml`); the container job adds the packages write permission for that job only.

## Additions in 0.2.0

| Threat | Control |
|---|---|
| Spoofing or tampering: DNS rebinding against the loopback listener | Host check in the launcher and in plain HTTP mode (ADR-071); the MCP endpoint checks Origin and Host |
| Spoofing: a browser trusts the local certificate for another name or host | the certificate names are loopback names only; it is in no trust store and is used only by the launcher on loopback (ADR-083) |
| Tampering: another local account or a web page points the broker at its own database | set-up routes need the launch token, a random value in the opened address, sent as a header (ADR-070); no CORS, so a web page cannot read or send it |
| Information disclosure: the database password | write-only in every view, never logged; stored in clear in the settings file, file mode `0600` on Unix (accepted, see residual risks) |
| Information disclosure: database host, name and user shown to anonymous visitors | banner and status show only whether a database is connected to an anonymous visitor; details and the reason only to a signed-in user (REQ-048, ADR-085) |
| Information disclosure: the launcher's key read by another account | key file mode `0600` in the user's configuration folder; the same protection as the other files of that account |
| Repudiation: who marked a service faulty | `faults.set_by` records the team, the account or the operator, and the time (REQ-056) |
| Elevation: a token used outside its team | fault and alias routes use the same scope check as the write routes (REQ-031) |
| Tampering: a half-written settings file | atomic write by rename; an unreadable file stops the launcher and is never overwritten |
| Prompt injection through an assistant using MCP | the tools can only set or clear faults (signal only); the token travels in a header, never in a tool argument |
| Supply chain: new crates `rmcp`, `open`, `toml`, `directories`, and `rcgen` as a runtime crate | Apache-2.0 or MIT, MSRV checked; `cargo tree` reviewed when added; Maven Central publication signed with a key only the tag job can read |
| User trust: unsigned executables | macOS and Windows may warn on the first run; the release notes give the one-time allow step; no signing in 0.2.0 (ADR-084) |

## Additions in 0.3.0

- Database names: one rule for every engine (letters, digits, underscore, at most 48 characters, starting with a letter), checked before any statement; quoted per dialect; values are always bound or prepared; no `KEYS` or user patterns in Redis.
- Database connections: TLS by default for hosts that are not on loopback, certificates always verified, for every way the database is given (set-up form, settings file, flag or environment: PostgreSQL and MySQL TLS forced, `redis://` refused off loopback, DynamoDB refuses plain HTTP to a named endpoint); a plain connection to another host needs an explicit opt-out: the saved checkbox `allowUnencrypted` on the form or the file, or `--database-allow-unencrypted` / `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true` for an address (ADR-090).
- Secrets: database passwords stay in the settings file (0600); the broker stores no cloud secret (DynamoDB uses the AWS default credential chain, ADR-092); driver error texts are cleaned before display.
- Outage declaration: team token and ownership (the same scope as the mark); the body is not used; history is append-only, with no route that changes or removes an entry.
- Memory engine: the initial administrator returns after each start; the engine is refused on any non-loopback address (ADR-091).
- New dependency trees (`aws-sdk-dynamodb`, `scylla`, `redis`) are checked for licences at coding time; the `cargo deny` advisory check of CI covers them.

## Additions in 0.4.0

- **Tampering with ownership**: a write checks the team state, the token and the owner in its own atomic step, so a removed or reassigned team cannot write after the change (ADR-115); the check is in the store, not in the route.
- **Elevation**: reassignment is for administrators only (REQ-082); removal for writers and administrators (REQ-036, a residual risk below). From 1.2.0 a browser import by any writer can replace another team's service definition (owner's decision, ADR-233; the audit names the account).
- **Information disclosure**: the broken-contract archive keeps the findings of a removed team's services, on purpose (ADR-116); the team's token is revoked at once.
- **Plain connections**: remote plain connections get an allow-list of routes and no cookie (ADR-118); a team token sent over them can be read on the network (accepted, ADR-100).
- **Container**: plain HTTP only with empty TLS variables (ADR-119); the mounted certificate is then not used.
- **Denial of service**: a removal deletes a team's data in one step on SQL; the key-value sweep runs in batches (ADR-117).
- **Repudiation**: removals and reassignments are not in the history; they are in the logs only (risk, see [removal](architecture-removal.md)).

## Additions in 0.6.0

- **XML injection**: the Camel XML route files are read with a hardened parser: DOCTYPE declarations refused, external entities and XInclude off, a size limit, and a failed file gives no calls (ADR-160).
- **Browser storage**: the splash keeps one version string under a fixed key in local storage; no server data reaches the script (ADR-155, ADR-157).
- **Content policy**: every HTML page now allows `script-src 'self'` and `img-src 'self'`; no inline script, no remote origin (ADR-156).
- **Public page**: `github_page/` is public and static: no script, no external resource, no personal address in the community documents, no internal workflow text; facts come from the changelog and release notes (ADR-166).
- **Supply chain**: the `png` crate (MIT OR Apache-2.0) is a dev-dependency only, for the picture test; no new runtime crate.

## Additions in 0.6.1

- **Network disclosure**: every connection that leaves the machine is HTTPS (REQ-145); the plain listener is on `127.0.0.1` only and refuses other machines at accept (ADR-169, ADR-171). Breaking for existing setups that used plain HTTP from another machine.
- **Downgrade at start-up**: no start without a certificate and key (ADR-170, REQ-147); a remote plain address left in the settings file stops the start (ADR-172); an expired certificate stops the start (ADR-172).
- **Key and certificate files**: the command never overwrites an existing file without `--force`; both keys (authority and server) are created with mode `0600` before their first byte is written (ADR-173, ADR-180). Windows: a new key file gets a protected access list for the current user, and the check refuses a key that other accounts can read (REQ-150, 1.0.1); the Windows tests run only in CI and have not been run yet.
- **Trust** (ADR-180): the command makes an authority (`tls/ca.crt`, key `tls/ca.key`) and a server certificate signed by it. Whoever holds the authority's key can sign certificates for any name, and every client that trusts `ca.crt` (through `caCertificate`) trusts them; so the authority key stays on the broker's machine, mode `0600`, and is never given to `serve`. The server key (`tls/broker.key`) is the only key `serve` reads, and a leaked server key lets its holder answer for the server's names until the certificate expires or is renewed (no revocation in 0.6.1).
- **Client check**: one rule in `contract-broker-client` for the plugin and the decorations (ADR-175); no new trust store is changed by the command.
- **Browser cookie over plain loopback**: the `Secure` cookie over `127.0.0.1` in Safari is to verify (ADR-178).
- **Supply chain**: no new runtime crate; `rcgen` and `x509-parser` now also serve the command (ADR-173).

## Residual risks

- A database address to another machine can still be plain when the operator uses the opt-out (`--database-allow-unencrypted`, `allowUnencrypted`); the operator's choice, recorded in the settings or the environment (ADR-090).

- A leaked team token writes for that team until revoked (accepted, business known limitation).
- Reads are open to anyone who reaches the broker: a network control is required.
- (0.6.1) Plain HTTP exists only on `127.0.0.1` (ADR-169): passwords, session cookies and team tokens sent over it can be read by other programs of the same machine (accepted by the user, option B; stated on the project page and in the README).
- The launcher's certificate is self-signed: a user who accepts its warning for another program on the same loopback port trusts that program for the session (accepted; the address is printed in the console).
- The sign-in lock can be triggered for any account, administrators included (0.4.1); the certificate is renewed by a restart (ADR-061); a Safari user may be unable to sign in over `serve`'s plain loopback HTTP (ADR-062, to verify at release; the launcher is HTTPS, ADR-082).
- Unsigned executables (ADR-084): Gatekeeper and SmartScreen may refuse or warn on the first run; no signing until the owner has a membership or certificate.
- Registration is open (business decision), limited per client address (0.4.1); untrusted accounts accumulate until disabled.
- Administration by command line needs shell access to the broker host; the page needs a signed-in administrator.
- The initial password is public in the documentation until the first change; whoever reaches a new broker first can sign in as `admin` (accepted by the user, ADR-048).
