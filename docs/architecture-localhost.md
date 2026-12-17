# Architecture: local use on one machine (0.6.1)

Business rules: [usage, REQ-123 and REQ-148](business-usage.md), [broker, REQ-044 and REQ-145](business-broker.md), [plugin, REQ-015 and REQ-105](business-plugin.md). Everything that runs on one machine uses the broker over HTTPS on `localhost` (the recommended way, and the one the README steps give), or over plain HTTP on `127.0.0.1` (the accepted local exception). Changing the scheme, the port and one plugin setting is enough.

## Broker side

- HTTPS: the main listener (`CONTRACTBROKER_LISTEN`, default `127.0.0.1:8080`) with the pair made by `contract_broker certificate` (see [certificate](architecture-certificate.md)), or the pair named in the settings. Both `localhost` and `127.0.0.1` are names of the default certificate.
- Plain HTTP: an opt-in loopback listener, `CONTRACTBROKER_HTTP_LISTEN=127.0.0.1:<port>` (or `--http-listen`). Any other address is refused at start-up (ADR-169, ADR-176).
- Host check (ADR-071) on the plain listener: `Host` must be the listen address, `localhost:<port>` or `[::1]:<port>`.
- The main listener serves every route over HTTPS; the plain listener serves every route to this machine only (see [listeners](architecture-listeners.md)).

## Local HTTPS steps

1. `contract_broker certificate` makes the authority `tls/ca.crt` and `tls/ca.key`, and the server pair `tls/broker.crt` and `tls/broker.key` signed by it, in the settings folder (names `localhost` and `127.0.0.1`, 365 days for the server certificate; ADR-180).
2. `contract_broker serve` starts the main listener over HTTPS on `127.0.0.1:8080`, with the default pair; the browser warns once about the certificate, which is not issued by a trusted authority.
3. The plugin uses `https://localhost:8080` and `caCertificate` pointing to `tls/ca.crt` (the authority, not the server certificate: a renewed server certificate then needs no change in the POM).

The README and [usage](business-usage.md) give these steps in full (REQ-148). The earlier `openssl` steps are removed: the command replaces them (ADR-173).

## Maven plugin side (REQ-015, REQ-105, ADR-133, ADR-175)

- `https://` to any host, with `caCertificate` (or `CONTRACTBROKER_CA_CERTIFICATE`) set to the authority file `tls/ca.crt` (PEM or DER, relative to the project). The file is added to the trust store of the plugin's own HTTP client only; the JDK authorities stay trusted.
- `http://127.0.0.1:<port>` is accepted with no certificate; the build log says once that the team token travels without encryption on this machine.
- `http://localhost`, `http://[::1]` and `http://` to any other address stop the build with the rule's message (REQ-015). Use `https://localhost` or `http://127.0.0.1`.
- The JDK checks the host name against the certificate: `localhost` or `127.0.0.1` must be in it, which the default names give.

## Decorations

The decorations use the same broker-address check, so they accept the same URLs (ADR-175).

## Launcher (unchanged)

- The double-click launcher serves HTTPS on `127.0.0.1:8080` with its own local certificate (`launcher.crt`, ECDSA P-256, names `localhost`, `127.0.0.1`, `::1`, valid 365 days, ADR-082, ADR-083). The launcher's certificate is not a certificate authority; a plugin that trusts it as `caCertificate` needs the JDK to accept the non-CA form (test of 0.5.0, ADR-146).

## Local stack (2.1.0, REQ-220, ADR-271)

- `deploy/local-stack/compose.yaml` with `.env.example`: a MySQL service (`mysql:latest`, health check, named volume, its TLS certificate for the name `mysql` made by `certificate-mysql` from the same authority and copied by `mysql-tls`), a one-shot `certificate` service that runs the broker image's `contract_broker certificate` (names `localhost`, `127.0.0.1` and `broker`) into a named volume on first start, and the broker service (HTTPS on `0.0.0.0:8443` in the container, the volume's pair with its chain, the database URL from the environment, started after MySQL is healthy). The broker mounts the volume read-only; the authority key sits in the same volume, which `serve` never reads (ADR-172).
- No private key and no password is in the repository: `.env` (the MySQL root password) is git-ignored; the authority `ca.crt` is copied out of the volume by the guide (`docs/usage-local-stack.md`) for clients.
- The compose file is tested by reading it (broker and MySQL services, the tag, no key file in the repository); the guide's steps are run by hand on a clean machine (as REQ-148).

## Decisions (0.6.1)

- **The command makes the certificates, not `openssl`** (ADR-173, ADR-180, REQ-146): the steps need no extra tool; the authority is the file the plugin trusts, and the server certificate it signs is the one `serve` loads.
- **Plain HTTP only to `127.0.0.1`** (ADR-169, user answer option B): `localhost` and `::1` are not accepted as plain HTTP by the plugin or the broker; the plain listener needs an explicit port.
- **Plugin trust through `caCertificate`** (ADR-133): not a JVM-wide trust store and not a system trust store change. Refused alternatives: installing the certificate in the JDK trust store (changes every program of the account) and a flag that turns off the certificate check (weakened trust).
- **Test certificates made at test time, never committed** (ADR-147): the Java test makes its certificate with `keytool` in a temporary folder and serves it with the JDK `HttpsServer`.

## Known limits

- `localhost` may resolve to `::1` on some systems, while the plain listener is `127.0.0.1` only; the fallback is `https://127.0.0.1:<port>` (the default certificate has that name).
- The JDK may refuse a non-CA self-signed leaf used as trust entry; the command's trust entry is the authority (a CA), so this does not apply to it.
- Browsers show a warning for the self-signed certificate; the user accepts it or adds it to the browser.
- Safari and `Secure` cookies over plain HTTP: to verify (ADR-178, see [transport](architecture-transport.md)).
- Plain HTTP on `127.0.0.1` sends passwords, session cookies and team tokens unencrypted to other programs of the same machine (accepted risk, stated on the project page and in the README).

## Security

- Certificate and key: operator-owned files in the settings folder; the key is created with mode `0600` on Unix and checked by the broker at start-up.
- No certificate is trusted for the whole machine: only the plugin's client trusts the file given to it.
- Test certificates are generated at test time and never committed.
