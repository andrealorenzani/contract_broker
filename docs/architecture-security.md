# Architecture: security

## Assets

- **Team write tokens**: allow writes for the services granted to one team.
- **Definitions and verification results**: contracts of the organisation's services; reads are open by design (business rule), so they are confidential only through the network.
- **Broker database**: holds the token hashes, the grants and all definitions.
- **Build machines**: run the plugin with the analysed project's bytecode and the token in the environment.

## Threat model (summary, STRIDE)

| Threat | Control |
|---|---|
| Spoofing: a stolen team token writes for the team's services | token limited to the team's grants (REQ-031); revocation at once (REQ-030); revocation checked on every request |
| Spoofing: a forged token | 256-bit random value; only the SHA-256 hash is stored; lookup by hash |
| Tampering: SQL injection through names or documents | parameterised queries only; names validated by `model` before the store |
| Tampering: a malicious OpenAPI or client document | size limit (default 10 MiB); strict JSON parsing with serde (depth limit); structural checks; the plugin validates the documents it reads with `swagger-parser`; external files are refused above 10 MiB before parsing, YAML is read into generic trees only, and Swagger 2.0 is converted before the upload |
| Repudiation: who published what | `publications` and `verification_runs` record the token id and the time |
| Information disclosure: token in logs, in POM, in the build output | tokens are read from the environment or a property, never written to the POM or the log; logs carry no token and no document body; the plugin redacts the token in its errors |
| Information disclosure: contracts read by unauthorised people | reads are open by business rule; deploy the broker on an internal network behind TLS (operator responsibility, documented in the README at release) |
| Information disclosure: database credentials | database URL from the environment; never logged |
| Denial of service: large or many requests | body limit (10 MiB) read in the handler after the token check, so only authenticated writes buffer a body (ADR-038); pool limit; statement timeout; no per-client rate limit in 0.0.1 (reverse proxy recommended) |
| Elevation: a team writes to another team's service | scope check on every write, in the same request as the token check |
| Elevation: web page injection | askama escaping; CSP `default-src 'none'`; no JavaScript |
| Code execution from the analysed project | bytecode is read, never loaded or run; YAML parsed into generic trees (no object construction) |

## Controls in detail

- **Token format**: prefix `cbt_` plus 32 random bytes in base64url (`rand` from the operating-system RNG). The prefix lets secret scanners find leaks.
- **Transport**: the broker speaks HTTP; TLS is terminated by a reverse proxy or the operator's ingress (0.0.1). The plugin refuses `http://` to a non-loopback broker unless `contractbroker.allowInsecureHttp=true`.
- **Validation**: service, version, environment, team and provider names use one pattern each (letters, digits, `.`, `_`, `-`; length limits); the path and the body must agree on names. Environment names are free text in the business rules; the pattern is the only restriction (to confirm).
- **Secrets at rest**: no clear token in the database; database credentials only from the environment.
- **One active token per team**: a partial unique index refuses a second active token for the same team (ADR-036); a leaked token is limited to one team and is revoked at once.
- **Audit**: the publications, the verification runs and the token revocations keep the time and the token id.
- **Headers**: `Content-Security-Policy`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` on the web page.
- **Errors**: messages do not reveal whether a token exists beyond 401 versus 403.

## Supply chain

- Rust: `Cargo.lock` committed; dependencies from crates.io only; licences checked by hand in the crate list (all permissive, GPL-3.0 compatible; see the quality document). Recommended later: `cargo audit` or `cargo deny` in CI (roadmap).
- Java: exact versions in the POMs; dependencies from Maven Central only; no shading in 0.0.1. Recommended later: a dependency vulnerability scan in CI (roadmap).
- GitHub Actions: pinned by commit hash (already in `build.yml`).

## Residual risks

- A leaked team token writes for that team until revoked (accepted, business known limitation).
- Reads are open to anyone who reaches the broker: a network control is required.
- Administration needs shell access to the broker host: the operators' access control is the protection.
