# Architecture: transport and TLS (0.1.0, launcher 0.2.0, rule of 0.6.1)

Business rules: [broker, REQ-043 to REQ-047](business-broker.md), [accounts, REQ-038](business-access.md), the launcher [REQ-046](business-start.md), the plugin [REQ-015](business-plugin.md). The listeners and the peer rule are in [listeners](architecture-listeners.md); the certificate command is in [certificate](architecture-certificate.md).

## Modes (0.6.1)

The broker has one HTTPS main listener and an optional plain listener on loopback only.

| Settings | What the broker does |
|---|---|
| a server certificate and key pair (settings, environment, flags, or the default pair of the settings folder) | main listener: HTTPS only, TLS 1.3 only, on `CONTRACTBROKER_LISTEN`, whatever the address |
| `CONTRACTBROKER_HTTP_LISTEN` set to `127.0.0.1:<port>` | plus a plain HTTP listener on that address, for the connections of this machine (ADR-169) |
| no pair found | refused: the start stops and the message names the files and the command (REQ-147) |
| only one of the pair set | refused (as before) |
| `CONTRACTBROKER_HTTP_LISTEN` set to any other address | refused (REQ-044) |

- The default `CONTRACTBROKER_LISTEN` is `127.0.0.1:8080`, served over HTTPS.
- The address must be an IP address and a port; a host name such as `localhost` is refused, so the check does not depend on DNS.
- The broker never generates a certificate at start. The command `certificate` and the double-click launcher do (ADR-173, ADR-082).
- The check runs before the database is contacted, so a wrong setting fails at once.

## Launcher mode (0.2.0, unchanged in 0.6.1)

The no-command launcher (REQ-046) always serves HTTPS on its loopback listener, default `127.0.0.1:8080` (ADR-082). It is the only process that generates a certificate without a command.

- Certificate: the one of the settings `[tls]` section when both paths are set (same rules as below); otherwise the local certificate.
- Local certificate (ADR-083): ECDSA P-256, self-signed, valid 365 days, names `127.0.0.1`, `::1` and `localhost` only, not a certificate authority. Files `launcher.crt` and `launcher.key` in the `tls` folder of the per-user configuration folder, next to `settings.toml`; the key file is created with mode `0600` on Unix.
- Reuse: the same certificate is kept while more than 30 days remain and its names are unchanged; otherwise a new one is made and a log line names the file. A new certificate makes the browser warn again.
- Trust: the certificate is in no operating-system or browser trust store. The browser shows its warning on the first visit; the user accepts the exception once.
- TLS 1.3 only, HTTP/1.1, the same timeouts and connection limit as the broker. The Host check of ADR-071 applies.
- No `Strict-Transport-Security` header on launcher responses.

## Certificate and key

- Both are PEM files, read once at start-up. The certificate file holds the chain, leaf certificate first. The key file holds a PKCS#8, PKCS#1 or SEC1 private key.
- On Unix the key file must not be readable by its group or by others. Otherwise the broker refuses to start and says how to fix it (`chmod 0400`, owner the broker's user).
- The broker logs the file paths and the listen address, never the key or its content.
- A missing or unreadable file, an invalid PEM, or a key that does not match the certificate stops the start-up.
- Expiry (0.6.1, ADR-172): a certificate past its end stops the start-up and names `contract_broker certificate --force`; 30 days or less left are logged as a warning.
- Renewal: replace the files (or run the command with `--force`) and restart the broker. There is no reload and no automatic issuance.
- Any certificate from a certificate authority the clients trust works. The command makes an authority (`tls/ca.crt`) and a server certificate signed by it (`tls/broker.crt`, ADR-180); the plugin trusts `ca.crt` through `caCertificate` (ADR-133), and `serve` loads only the server pair.

## TLS settings

- TLS 1.3 only, by configuration: the server is built with TLS 1.3 as its only protocol version, with the `rustls` 0.23 defaults for TLS 1.3 cipher suites and the `ring` provider. The `rustls` build also contains TLS 1.2 code, because `sqlx` enables its `tls12` feature; the server configuration never offers it, and a test checks that a TLS 1.2-only client is refused. No client certificates.
- A connection that does not finish its handshake within 10 seconds is closed.
- HTTP/1.1 only (no HTTP/2). A client has 30 seconds to send the request headers; the same limit applies while an idle kept-alive connection waits for its next request.
- At most 1024 connections are open at once; further connections wait at accept.
- On SIGINT or SIGTERM the broker stops accepting, lets open requests finish for up to 10 seconds, then exits.
- Every response of the main listener carries `Strict-Transport-Security: max-age=31536000`. Launcher and plain loopback responses do not.

## Session cookie and credentials

- The session cookie `cb_session` is always `HttpOnly`, `SameSite=Strict`, `Path=/` and `Secure`, in every mode (ADR-062, ADR-178).
- Passwords, session cookies and team tokens travel over HTTPS from any machine. Over plain HTTP they travel only on the loopback listener, from this machine (ADR-171). The broker never accepts them in clear from another machine.
- Risk to verify at build (ADR-178): Safari may not store a `Secure` cookie received over plain HTTP, even on `127.0.0.1`, so sign-in over the plain listener may fail there. Firefox is checked by the browser test. The launcher and the HTTPS listener are not affected. If Safari refuses, sign-in over plain HTTP is unavailable in that browser: a product decision then (REQ-045 and REQ-123 would be rewritten).

## Plugin and decorations

- The rule is in the shared broker-address check of `contract-broker-client` (ADR-175), used by the Maven plugin and by the decorations: `https://` to any host; `http://` only to the literal address `127.0.0.1`; any other `http://` (including `localhost` and `::1`) stops the build or the run with a message that names the rule (REQ-015, REQ-145).
- For the plain loopback case the build log says once that the team token travels without encryption on this machine.
- The property `contractbroker.allowInsecureHttp` is ignored; a value set in the POM only logs a warning.

## Container

- The image sets `CONTRACTBROKER_LISTEN=0.0.0.0:8443` and the certificate paths `/run/contract-broker/tls/tls.crt` and `/run/contract-broker/tls/tls.key`. It contains no certificate and no key, and no plain listener setting (ADR-179).
- The operator mounts a directory holding both files, read-only, owned so that UID 65532 (the distroless `nonroot` user) can read the key. Without the mounted files the container stops at start-up (REQ-041, REQ-147). See [container image](architecture-container.md).
- The health check (`contract_broker health`) probes the main listener over HTTPS with the configured certificate, as before.

## Start-up order

1. Parse `CONTRACTBROKER_LISTEN`, the plain address and the TLS settings; refuse a non-loopback plain address, a half pair, and a plain address left by an earlier version.
2. Resolve the pair: explicit settings first, else the default pair of the settings folder; refuse when none is usable (ADR-172).
3. Read the certificate and key: file checks, PEM, key and certificate match, TLS 1.3 configuration, expiry. In launcher mode without a configured pair, make or reuse the local certificate first.
4. Connect to the database, run the migrations, create the initial administrator if none exists (ADR-048). The launcher may start without a database (ADR-067).
5. Bind the main listener (HTTPS) and, when set, the loopback plain listener. Log: `serving HTTPS on <address>`, or `serving HTTPS with a local certificate on <address>` in launcher mode, and `serving plain HTTP on 127.0.0.1:<port>, this machine only`.

## Components (Rust, module `transport`)

| Part | Role |
|---|---|
| listen address and mode | parses the addresses; applies the loopback rule of the plain listener and the pair rule |
| certificate loader | reads the PEM files, checks the key file mode on Unix and the expiry, builds the TLS 1.3 server configuration |
| local certificate (`local_cert`) | makes or reuses the launcher's certificate; the command `certificate` uses the same generator for the authority and the server certificate signed by it (ADR-173, ADR-180) |
| accept loop | accepts TCP connections; runs the TLS handshake with its timeout on the main listener; on the plain listener closes a connection from another machine at once; serves each connection with the axum router through `hyper-util` (HTTP/1.1 only, 30-second header timeout) |
| HSTS layer | adds the header on the main listener only |
| host check (ADR-071) | refuses a `Host` other than the allowed names on the launcher and on the plain listener |

`config` only holds the raw settings; `app` calls `transport` in the start-up order above.

## Decisions

- **Broker serves HTTPS itself** (ADR-059, amended 0.6.1): one process, one listener protocol for remote machines; no proxy needed to be secure. Alternatives: a reverse proxy (refused by the user), `axum-server`, `native-tls` or OpenSSL, TLS 1.2 as well.
- **TLS 1.3 only** (ADR-059): the strictest set the project's clients support (JDK 17, current browsers). Enforced in the server configuration, not by the build.
- **HTTP/1.1 only, 30-second header timeout** (ADR-059, refined at 0.1.0): the header timeout covers the first byte and the idle wait between kept-alive requests, so a slow or idle client cannot hold a slot.
- **Plain HTTP on loopback only, opt-in** (ADR-169, replaces ADR-060 and the 0.4.0 plain modes ADR-100, ADR-101, ADR-118).
- **Launcher HTTPS with a local certificate** (ADR-082): the double-click start is HTTPS, so the `Secure` cookie works in every browser.
- **Local certificate: ECDSA P-256, 365 days, loopback names, reused while valid, in no trust store** (ADR-083).
- **PEM files by path, restart to renew** (ADR-061). Alternatives: key content in environment variables (visible to the process environment), PKCS#12 (a password in the configuration), hot reload.
- **Cookie always `Secure`** (ADR-062).
- **Startup refuses without a pair** (ADR-170, ADR-172); the default pair in the settings folder (ADR-172). The pair is the server certificate and its key: a CA used as server certificate is refused by rustls, so the command signs the server certificate with a separate authority (ADR-180).
- Crates: `tokio-rustls` 0.26.6, `rustls` 0.23.46 (`ring`, `std`), `rustls-pki-types` 1.16.0, `hyper-util` 0.1.21 (`server-auto`, `tokio`); `rcgen` 0.14.10 (`ring`, PEM) for the launcher's and the command's certificate and the tests; `x509-parser` for reading certificates (see [quality](architecture-quality.md)).

## Tests (0.6.1)

- Address rules: `127.0.0.1` accepted for the plain listener; `127.0.0.2`, `::1`, `localhost`, `0.0.0.0`, `::`, a LAN address and `::ffff:127.0.0.1` refused for it; any address accepted for the main listener with a pair; a half pair refused.
- Certificate loading: missing file, invalid PEM, mismatched key, key readable by group or others (Unix), expired certificate, each refused with a message that names the file.
- Main listener: an HTTPS request over TLS 1.3 succeeds with the test certificate as trust anchor and carries HSTS; a TLS 1.2-only client fails; a plain HTTP request to the HTTPS port fails; every route answers over HTTPS on a non-loopback address.
- Plain listener: a loopback peer gets every route and no HSTS; a non-loopback peer is closed at once (REQ-044).
- Launcher certificate: names are the loopback names only; key mode `0600` on Unix; reused while more than 30 days remain; regenerated near expiry or when the names change; TLS 1.3 only; no HSTS (REQ-046).
- Cookie: sign-in responses carry `Secure` in every mode.
- Start-up: no pair stops the start and names the files and the command; a plain address left from 0.4.0 stops it; the default pair is used when present.
- Container: the Dockerfile test checks the port, the listen address, the certificate paths, no certificate or key copied into the image, no plain listener setting, and the `nonroot` runtime.

## Known limitations

- No automatic renewal and no file watch. Reload: from 1.0.1 by the configuration page only (ADR-184); the command line still needs a restart (`--force` to replace).
- TLS 1.3 only; no client certificates; no OCSP stapling.
- The launcher's and the command's certificates make the browser warn on the first visit (and after each regeneration).
- Safari may refuse the `Secure` cookie over the plain loopback listener (ADR-178; to verify on a Mac before release).
- HSTS keeps browsers on HTTPS for a year after the last HTTPS response of the main listener, also for `localhost`.

## 1.0.1 (planned): loopback switch and key files

- Plain HTTP on `127.0.0.1` stays an opt-in listener, off by default (already so in the code: `--http-listen` or `CONTRACTBROKER_HTTP_LISTEN` must be set); 1.0.1 adds the tests of the default and rewrites the business texts (ADR-190). No other address is accepted for it.
- The key-file check moves to `transport/key_check.rs`: Unix host unchanged; container relaxed when the owner differs (ADR-185); Windows through the security API (ADR-186, `transport/windows_acl.rs`, `cfg(windows)`).
