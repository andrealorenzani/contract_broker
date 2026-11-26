# Architecture: transport and TLS (0.1.0)

Business rules: [broker, REQ-043 to REQ-045](business-broker.md) and [accounts, REQ-038](business-access.md). The Maven plugin's opt-in is REQ-015 ([plugin](business-plugin.md)).

## Two modes, one listener

The broker has exactly one listener. Which mode it runs in depends on the settings it is given:

| Settings | Mode | What the broker does |
|---|---|---|
| `CONTRACTBROKER_TLS_CERT` and `CONTRACTBROKER_TLS_KEY` both set | HTTPS | serves HTTPS only, on `CONTRACTBROKER_LISTEN`, whatever the address. No plain HTTP listener exists. |
| Neither set | plain HTTP, local only | serves plain HTTP only if `CONTRACTBROKER_LISTEN` is a numeric loopback address (`127.0.0.0/8` or `::1`). Any other address stops the start-up. |
| Only one of the two set | refused | stops the start-up with a message that names the missing setting. |

- The default `CONTRACTBROKER_LISTEN` is `127.0.0.1:8080`, so a broker started without any setting is in plain HTTP mode on loopback.
- The address must be an IP address and a port. A host name such as `localhost` is refused, so the check does not depend on DNS; use `127.0.0.1`.
- Without a certificate and key the broker never generates a self-signed certificate, and no option turns the loopback rule off (REQ-044).
- The check runs before the database is contacted, so a wrong setting fails at once.

## Certificate and key

- Both are PEM files, read once at start-up. The certificate file holds the chain, leaf certificate first. The key file holds a PKCS#8, PKCS#1 or SEC1 private key.
- On Unix the key file must not be readable by its group or by others. Otherwise the broker refuses to start and says how to fix it (`chmod 0400`, owner the broker's user).
- The broker logs the file paths and the listen address, never the key or its content.
- A missing or unreadable file, an invalid PEM, or a key that does not match the certificate stops the start-up.
- Renewal: replace the files and restart the broker. There is no reload and no automatic issuance.
- Any certificate from a certificate authority the clients trust works. A Maven plugin uses the JDK's trust store: an internal certificate authority must be added to it.

## TLS settings

- TLS 1.3 only, by configuration: the server is built with TLS 1.3 as its only protocol version, with the `rustls` 0.23 defaults for TLS 1.3 cipher suites and the `ring` provider. The `rustls` build also contains TLS 1.2 code, because `sqlx` enables its `tls12` feature; the server configuration never offers it, and a test checks that a TLS 1.2-only client is refused. No client certificates.
- A connection that does not finish its handshake within 10 seconds is closed.
- HTTP/1.1 only (no HTTP/2). A client has 30 seconds to send the request headers; the same limit applies while an idle kept-alive connection waits for its next request, and a connection that misses it is closed.
- At most 1024 connections are open at once; further connections wait at accept.
- On SIGINT or SIGTERM the broker stops accepting, lets open requests finish for up to 10 seconds, then exits.
- Every response in HTTPS mode carries `Strict-Transport-Security: max-age=31536000`. Plain HTTP responses do not.

## Session cookie and credentials

- The session cookie `cb_session` is always `HttpOnly`, `SameSite=Strict`, `Path=/` and `Secure`, in both modes. The former setting `CONTRACTBROKER_SECURE_COOKIES` is removed.
- Passwords, write tokens and session cookies are accepted only over HTTPS, or on the plain listener of a loopback address. The broker itself never accepts a credential in clear from a non-loopback address, because in plain mode it has no non-loopback listener.
- Consequence to verify at release: Safari may not store a `Secure` cookie received over plain HTTP, even on loopback, so the plain mode may not sign in there.

## Plugin

- The Maven plugin refuses `http://` to a non-loopback broker unless the user sets `contractbroker.allowInsecureHttp=true` (REQ-015, implemented in 0.0.1). This is the one exception to REQ-045, and the user's own choice.
- A plugin with the opt-in still cannot reach a broker in plain mode from another machine: the broker does not listen there. The opt-in only matters for an intermediary the operator puts in front.

## Container

- The image sets `CONTRACTBROKER_LISTEN=0.0.0.0:8443` and the certificate paths `/run/contract-broker/tls/tls.crt` and `/run/contract-broker/tls/tls.key`. It contains no certificate and no key.
- The operator mounts a directory holding both files, read-only, owned so that UID 65532 (the distroless `nonroot` user) can read the key. Without the mounted files the container stops at start-up (REQ-044). See [container image](architecture-container.md).

## Start-up order

1. Parse `CONTRACTBROKER_LISTEN` and the TLS settings; decide the mode; refuse the unsafe combinations.
2. Read the certificate and key (HTTPS mode): file checks, PEM, key and certificate match, TLS 1.3 configuration.
3. Connect to the database, run the migrations, create the initial administrator if none exists (ADR-048).
4. Bind the listener and serve. Log one line: `serving HTTPS on <address>`, or `serving plain HTTP on <address>, local use only`.

## Components (Rust, module `transport`)

| Part | Role |
|---|---|
| listen address and mode | parses the address, applies the loopback rule and the TLS pair rule |
| certificate loader | reads the PEM files, checks the key file mode on Unix, builds the TLS 1.3 server configuration |
| accept loop | accepts TCP connections, runs the TLS handshake with its timeout, serves each connection with the axum router through `hyper-util` (HTTP/1.1 only, 30-second header read timeout); plain mode skips the handshake |
| HSTS layer | adds the header in HTTPS mode only |

`config` only holds the raw settings; `app` calls `transport` in the start-up order above.

## Decisions

- **Broker serves HTTPS itself** (ADR-059): one process, one listener, one protocol; no proxy needed to be secure. Alternatives: a reverse proxy (refused by the user), `axum-server`, `native-tls` or OpenSSL, TLS 1.2 as well.
- **TLS 1.3 only** (ADR-059): the strictest set that the project's clients support (JDK 17, current browsers). Enforced in the server configuration, not by the build: TLS 1.2 code is compiled in through `sqlx`. Consequence: clients without TLS 1.3 cannot connect.
- **HTTP/1.1 only, 30-second header timeout** (ADR-059, refinement at 0.1.0): the header timeout covers the first byte and the idle wait between kept-alive requests, so a slow or idle client cannot hold a slot.
- **Plain HTTP only on loopback, checked on the address** (ADR-060): a numeric address check at start-up, not a check per request, so no network client can reach a plain listener.
- **PEM files by path, restart to renew** (ADR-061). Alternatives: key content in environment variables (visible to the process environment), PKCS#12 (a password in the configuration), hot reload.
- **Cookie always `Secure`** (ADR-062): no setting can turn it off.
- Crates: `tokio-rustls` 0.26.6, `rustls` 0.23.46 (`ring`, `std`), `rustls-pki-types` 1.16.0, `hyper-util` 0.1.21 (`server-auto`, `tokio`); `rcgen` 0.14.10 in tests only (see [quality](architecture-quality.md)).

## Tests

- Address rules: `127.0.0.1`, `127.0.0.2` and `::1` accepted in plain mode; `0.0.0.0`, `::`, a LAN address, `::ffff:127.0.0.1` and `localhost` refused; a TLS pair with any address accepted; one of the pair refused.
- Certificate loading: missing file, invalid PEM, mismatched key, key readable by group or others (Unix), each refused with a message that names the file.
- Listener: an HTTPS request over TLS 1.3 succeeds with the test certificate as trust anchor and carries HSTS; a TLS 1.2-only client fails; a plain HTTP request to the HTTPS port fails; in plain mode the response has no HSTS.
- Cookie: sign-in responses carry `Secure` in both modes.
- Container: the Dockerfile test checks the port, the listen address, the certificate paths, no certificate or key copied into the image, and the `nonroot` runtime.

## Known limitations

- No certificate reload and no automatic renewal (restart needed).
- TLS 1.3 only; no client certificates; no OCSP stapling.
- Safari may refuse the `Secure` cookie over plain loopback HTTP (to verify at release).
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response.
