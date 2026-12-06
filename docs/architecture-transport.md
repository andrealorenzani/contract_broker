# Architecture: transport and TLS (0.1.0, launcher 0.2.0)

Business rules: [broker, REQ-043 to REQ-045](business-broker.md), [accounts, REQ-038](business-access.md) and the launcher, [REQ-046](business-start.md). The Maven plugin's opt-in is REQ-015 ([plugin](business-plugin.md)).

## Two modes, one listener

The broker has exactly one listener. Which mode it runs in depends on the settings it is given:

| Settings | Mode | What the broker does |
|---|---|---|
| `CONTRACTBROKER_TLS_CERT` and `CONTRACTBROKER_TLS_KEY` both set | HTTPS | serves HTTPS only, on `CONTRACTBROKER_LISTEN`, whatever the address. The optional token listener (0.4.0, `CONTRACTBROKER_HTTP_LISTEN`) is the only other plain one. |
| Neither set | plain HTTP | serves plain HTTP on `CONTRACTBROKER_LISTEN` from 0.4.0 on any address, with the peer rule of [listeners](architecture-listeners.md) (ADR-100, ADR-101; before 0.4.0 only a loopback address, which the start-up enforced). |
| Only one of the two set | refused | stops the start-up with a message that names the missing setting. |

- The default `CONTRACTBROKER_LISTEN` is `127.0.0.1:8080`, so a broker started without any setting is in plain HTTP mode on loopback.
- The address must be an IP address and a port. A host name such as `localhost` is refused, so the check does not depend on DNS; use `127.0.0.1`.
- Without a certificate and key the broker never generates a self-signed certificate, and no option turns the loopback rule off (REQ-044; 0.4.0: the peer rule of ADR-101 applies). The one exception is the launcher, next section (ADR-082).
- The check runs before the database is contacted, so a wrong setting fails at once.

## Launcher mode (0.2.0)

The no-command launcher (REQ-046) always serves HTTPS on its loopback listener, default `127.0.0.1:8080` (ADR-082). It is the only process that generates a certificate.

- Certificate: the one of the settings `[tls]` section when both paths are set (same rules as below); otherwise the local certificate.
- Local certificate (ADR-083): ECDSA P-256, self-signed, valid 365 days, names `127.0.0.1`, `::1` and `localhost` only. Files `launcher.crt` and `launcher.key` in the `tls` folder of the per-user configuration folder, next to `settings.toml`; the key file is created with mode `0600` on Unix.
- Reuse: the same certificate is kept while more than 30 days remain and its names are unchanged. Otherwise a new one is made and a log line names the file. A new certificate makes the browser warn again.
- Trust: the certificate is in no operating-system or browser trust store. The browser shows its warning on the first visit; the user accepts the exception once.
- TLS 1.3 only, HTTP/1.1, the same timeouts and connection limit as the broker. The Host check of ADR-071 applies: `Host` must be the listen address, `localhost:<port>` or `[::1]:<port>`.
- No `Strict-Transport-Security` header: browsers ignore it on IP addresses and it would pin `localhost` beyond the life of the certificate.
- Start-up line: `serving HTTPS with a local certificate on <address>` (or with the configured certificate: `serving HTTPS on <address>`).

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
- Every response of `serve` in HTTPS mode carries `Strict-Transport-Security: max-age=31536000`. Launcher responses and plain HTTP responses do not.

## Session cookie and credentials

- The session cookie `cb_session` is always `HttpOnly`, `SameSite=Strict`, `Path=/` and `Secure`, in every mode. The former setting `CONTRACTBROKER_SECURE_COOKIES` is removed.
- Passwords and session cookies are accepted only over HTTPS, or on a plain loopback connection; write tokens and reads are accepted over plain HTTP from any address (0.4.0, ADR-100, ADR-101). Remote plain connections use an allow-list and drop the `Cookie` header (ADR-118). The broker never accepts a password or session cookie in clear from a non-loopback address, because in plain mode it has no non-loopback listener.
- Consequence to verify at release: Safari may not store a `Secure` cookie received over plain HTTP, even on loopback, so the plain mode of `serve` may not sign in there. The launcher is HTTPS, so the cookie is received over an origin the user accepted; Safari's behaviour with it is to verify on a Mac (ADR-082).

## Plugin

- The Maven plugin warns about `http://` to a non-loopback broker (REQ-015; 0.4.0: no refusal, ADR-112).
- A plugin with the opt-in still cannot reach a broker in plain mode from another machine: the broker does not listen there. The opt-in only matters for an intermediary the operator puts in front.

## Container

- The image sets `CONTRACTBROKER_LISTEN=0.0.0.0:8443` and the certificate paths `/run/contract-broker/tls/tls.crt` and `/run/contract-broker/tls/tls.key`. It contains no certificate and no key.
- The operator mounts a directory holding both files, read-only, owned so that UID 65532 (the distroless `nonroot` user) can read the key. Without the mounted files the container stops at start-up (REQ-044). See [container image](architecture-container.md).

## Start-up order

1. Parse `CONTRACTBROKER_LISTEN` and the TLS settings; decide the mode; refuse the unsafe combinations.
2. Read the certificate and key (HTTPS mode): file checks, PEM, key and certificate match, TLS 1.3 configuration. In launcher mode without a configured pair, make or reuse the local certificate first.
3. Connect to the database, run the migrations, create the initial administrator if none exists (ADR-048). The launcher may start without a database (ADR-067).
4. Bind the listener and serve. Log one line: `serving HTTPS on <address>`, `serving HTTPS with a local certificate on <address>`, or `serving plain HTTP on <address>, local use only`.

## Components (Rust, module `transport`)

| Part | Role |
|---|---|
| listen address and mode | parses the address, applies the loopback rule and the TLS pair rule |
| certificate loader | reads the PEM files, checks the key file mode on Unix, builds the TLS 1.3 server configuration |
| local certificate (`local_cert`, 0.2.0) | makes or reuses the launcher's certificate with `rcgen` (ECDSA P-256, loopback names, key mode `0600`) |
| accept loop | accepts TCP connections, runs the TLS handshake with its timeout, serves each connection with the axum router through `hyper-util` (HTTP/1.1 only, 30-second header read timeout); plain mode skips the handshake |
| HSTS layer | adds the header in `serve`'s HTTPS mode only |
| host check (0.2.0) | refuses a `Host` other than the allowed names in launcher and plain modes (ADR-071) |

`config` only holds the raw settings; `app` calls `transport` in the start-up order above.

## Decisions

- **Broker serves HTTPS itself** (ADR-059): one process, one listener, one protocol; no proxy needed to be secure. Alternatives: a reverse proxy (refused by the user), `axum-server`, `native-tls` or OpenSSL, TLS 1.2 as well.
- **TLS 1.3 only** (ADR-059): the strictest set that the project's clients support (JDK 17, current browsers). Enforced in the server configuration, not by the build: TLS 1.2 code is compiled in through `sqlx`. Consequence: clients without TLS 1.3 cannot connect.
- **HTTP/1.1 only, 30-second header timeout** (ADR-059, refinement at 0.1.0): the header timeout covers the first byte and the idle wait between kept-alive requests, so a slow or idle client cannot hold a slot.
- **Plain HTTP by peer** (ADR-060, superseded in 0.4.0 by ADR-100 and ADR-101): the peer address decides the routes, see [listeners](architecture-listeners.md).
- **Launcher HTTPS with a local certificate** (ADR-082, amends the rule of ADR-060 for the launcher only): the double-click start is HTTPS, so the `Secure` cookie works in every browser; the rule against generated certificates stays for `serve`.
- **Local certificate: ECDSA P-256, 365 days, loopback names, reused while valid, in no trust store** (ADR-083). Alternatives: a new certificate at each start (a new browser exception each time), a trust-store installation (changes what the account trusts).
- **PEM files by path, restart to renew** (ADR-061). Alternatives: key content in environment variables (visible to the process environment), PKCS#12 (a password in the configuration), hot reload.
- **Cookie always `Secure`** (ADR-062): no setting can turn it off.
- Crates: `tokio-rustls` 0.26.6, `rustls` 0.23.46 (`ring`, `std`), `rustls-pki-types` 1.16.0, `hyper-util` 0.1.21 (`server-auto`, `tokio`); `rcgen` 0.14.10 (`ring`, PEM) for the launcher's local certificate and the tests (see [quality](architecture-quality.md)).

## Tests

- Address rules: `127.0.0.1`, `127.0.0.2` and `::1` accepted in plain mode; `0.0.0.0`, `::`, a LAN address, `::ffff:127.0.0.1` and `localhost` refused; a TLS pair with any address accepted; one of the pair refused.
- Certificate loading: missing file, invalid PEM, mismatched key, key readable by group or others (Unix), each refused with a message that names the file.
- Listener: an HTTPS request over TLS 1.3 succeeds with the test certificate as trust anchor and carries HSTS; a TLS 1.2-only client fails; a plain HTTP request to the HTTPS port fails; in plain mode the response has no HSTS.
- Launcher certificate: names are the loopback names only; key mode `0600` on Unix; reused while more than 30 days remain; regenerated near expiry or when the names change; the launcher answers TLS 1.3, refuses a TLS 1.2-only client and sends no HSTS (REQ-046, REQ-044).
- Cookie: sign-in responses carry `Secure` in every mode.
- Container: the Dockerfile test checks the port, the listen address, the certificate paths, no certificate or key copied into the image, and the `nonroot` runtime.

## Known limitations

- No certificate reload and no automatic renewal of a configured certificate (restart needed).
- TLS 1.3 only; no client certificates; no OCSP stapling.
- The launcher's certificate makes the browser warn on the first visit and after each regeneration (yearly, or when the files are removed).
- Safari may refuse the `Secure` cookie over `serve`'s plain loopback HTTP, and its behaviour with the launcher's certificate is to verify on a Mac before release (ADR-062, ADR-082).
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response of `serve`.
