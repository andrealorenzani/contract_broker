# Architecture: security

## Assets

- **Team write tokens**: allow writes for the services granted to one team.
- **Accounts and sessions** (0.1.0): password hashes, the roles, and the session cookies that act as a signed-in user.
- **Definitions and verification results**: contracts of the organisation's services; reads are open by design (business rule), so they are confidential only through the network.
- **Broker database**: holds the token and session hashes, the password hashes, the grants and all definitions.
- **TLS private key** (0.1.0): the key file of the broker's certificate, on the host or in the mounted container directory; readable by the broker's user only.
- **Build machines**: run the plugin with the analysed project's bytecode and the token in the environment.

## Threat model (summary, STRIDE)

| Threat | Control |
|---|---|
| Spoofing: a stolen team token writes for the team's services | token limited to the team's grants (REQ-031); revocation at once (REQ-030); revocation checked on every request |
| Spoofing: a forged token or session | 256-bit random values; only SHA-256 hashes stored; lookup by hash |
| Spoofing: guessing a password | Argon2id (cost per attempt, about 50 to 100 ms per try on the reference server); at most 4 hashes at a time; no login rate limit in 0.1.0 (residual, future work) |
| Spoofing: an account name is probed | sign-in gives the same 401 for unknown, wrong and disabled; a dummy hash equalises the time (registration still reveals a taken name, 409) |
| Spoofing: session fixation | a new session on each sign-in; the old one is deleted |
| Spoofing: a fake broker answers the client | HTTPS with a certificate the client trusts (the browser, the JDK trust store of the plugin); the broker never generates a self-signed certificate (REQ-044) |
| Tampering: a downgrade of the transport | TLS 1.3 only (ADR-059); no plain listener off loopback (ADR-060); HSTS in HTTPS mode |
| Tampering: SQL injection through names or documents | parameterised queries only; names validated by `model` and `account` before the store |
| Tampering: a malicious OpenAPI or client document | size limit (default 10 MiB); strict JSON parsing with serde (depth limit); structural checks; the plugin validates the documents it reads with `swagger-parser`; external files are refused above 10 MiB before parsing, YAML is read into generic trees only, and Swagger 2.0 is converted before the upload |
| Tampering: cross-site request forgery on the configuration page | `SameSite=Strict` cookie; JSON content type required on session routes (sign-in and registration included); `X-CSRF-Token` derived from the session; `Origin` host checked when sent (see [configuration page](architecture-config-page.md)) |
| Repudiation: who published, deployed, verified, changed what | `publications`, `deployments`, `verification_runs` record the token id; administration logs the acting account and the change |
| Information disclosure: token, password or session in logs, in POM, in the build output | tokens read from the environment or a property, never written to the POM or the log; logs carry no token, password, session and no document body; the plugin redacts the token in its errors |
| Information disclosure: passwords, tokens and session cookies on the network | HTTPS in HTTPS mode (ADR-059); plain HTTP only on a loopback address (ADR-060); `Secure` cookie always (ADR-062); the plugin refuses plain HTTP to a remote broker unless opted in (REQ-015) |
| Information disclosure: contracts read by unauthorised people | reads are open by business rule; the broker serves them over HTTPS when it has a certificate; restricting the network is the operator's responsibility (documented in the README at release) |
| Information disclosure: settings page shows secrets | the settings view has no database user, password, token or session |
| Information disclosure: database credentials | database URL from the environment; never logged |
| Denial of service: slow or many connections | TLS handshake timeout 10 s; 30 s to read request headers, also on idle kept-alive connections; HTTP/1.1 only; at most 1024 open connections (0.1.0); request timeout |
| Denial of service: large or many requests | body limit (10 MiB, 16 KiB for administration, 4 KiB for registration and sign-in) read after the check; pool limit; statement timeout; hashing limited to 4 at a time; password at most 1024 bytes; no per-client rate limit yet (reverse proxy recommended) |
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
- **Transport** (0.1.0, [transport](architecture-transport.md)): with a certificate and key the broker serves HTTPS only, TLS 1.3 only, on its one listener (ADR-059). Without them it serves plain HTTP only on a loopback address and refuses to start on any other (ADR-060). The key file must not be readable by group or others on Unix (ADR-061). The plugin refuses `http://` to a non-loopback broker unless `contractbroker.allowInsecureHttp=true` (REQ-015, ADR-026).
- **Validation**: service, version, environment, team and provider names use one pattern each (letters, digits, `.`, `_`, `-`; length limits); every name starts with a letter or digit; usernames are lowercase `[a-z0-9._-]`, 3 to 64 characters; the path and the body must agree on names.
- **Secrets at rest**: no clear token, password or session in the database; database credentials only from the environment.
- **One active token per team**: a partial unique index refuses a second active token for the same team (ADR-036); a leaked token is limited to one team and is revoked at once.
- **Audit**: publications, verification runs, deployments and token revocations keep the time and the token id; administration changes are logged with the acting account.
- **Headers**: pages carry `Content-Security-Policy`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`; in HTTPS mode `Strict-Transport-Security: max-age=31536000`; `Cache-Control: no-store` on sign-in, configuration and data pages and on token and session responses.
- **Errors**: messages do not reveal whether a token exists beyond 401 versus 403; sign-in gives one message for every refusal.
- **Container** (0.1.0): no credential and no certificate or key in the image; non-root distroless runtime; configuration and the mounted certificate at run time only; the container stops without them (REQ-044).

## Supply chain

- Rust: `Cargo.lock` committed; dependencies from crates.io only; licences checked by hand in the crate list (all permissive, GPL-3.0 compatible; see the quality document). 0.1.0 adds `argon2` (MIT OR Apache-2.0) and the TLS crates `tokio-rustls`, `rustls` (ring provider, Apache-2.0 OR ISC OR MIT), `ring` (Apache-2.0 AND ISC), `rustls-pki-types`, `hyper-util` (MIT); `rcgen` is a test-only crate. Recommended later: `cargo audit` or `cargo deny` in CI (roadmap).
- Container: base images `rust:1-bookworm` and `gcr.io/distroless/cc-debian12:nonroot`, pinned by tag (digest pinning later, roadmap).
- Java: exact versions in the POMs; dependencies from Maven Central only; no shading. Recommended later: a dependency vulnerability scan in CI (roadmap).
- GitHub Actions: pinned by commit hash (already in `build.yml`); the container job adds the packages write permission for that job only.

## Residual risks

- A leaked team token writes for that team until revoked (accepted, business known limitation).
- Reads are open to anyone who reaches the broker: a network control is required.
- Plain HTTP exists only on a loopback address without a certificate (ADR-060): credentials then cross only the local machine. A network deployment needs a certificate.
- No login rate limit in 0.1.0 (see above); the certificate is renewed by a restart (ADR-061); a Safari user may be unable to sign in over plain loopback HTTP (ADR-062, to verify at release).
- No login rate limit in 0.1.0; registration is open (business decisions); untrusted accounts accumulate until disabled.
- Administration by command line needs shell access to the broker host; the page needs a signed-in administrator.
- The initial password is public in the documentation until the first change; whoever reaches a new broker first can sign in as `admin` (accepted by the user, ADR-048).
