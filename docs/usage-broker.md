# Usage: broker

How to start the broker, its options, HTTPS and certificates, plain HTTP, the double-click start and the container. The [README](../README.md#usage) starts the broker over HTTPS on `127.0.0.1`; this document holds every setting. The broker serves HTTPS only on its main listener; plain HTTP exists only on `127.0.0.1`, when asked.

## Minimal start (HTTPS on 127.0.0.1)

From the repository root, with the latest stable Rust installed, and with the database address of [database](usage-database.md) exported:

```sh
cargo build --release
./target/release/contract_broker certificate \
  --ca local-tls/ca.crt --ca-key local-tls/ca.key \
  --certificate local-tls/broker.crt --key local-tls/broker.key
export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
./target/release/contract_broker serve --tls-cert local-tls/broker.crt --tls-key local-tls/broker.key
```

The broker serves HTTPS on `127.0.0.1:8080`, the default of `CONTRACTBROKER_LISTEN`. Without a certificate and key it does not start. Leave it running and use another terminal for the next steps.

## Running the broker

```sh
export CONTRACTBROKER_DATABASE_URL=postgres://user:password@host/database
export CONTRACTBROKER_LISTEN=0.0.0.0:8443
export CONTRACTBROKER_TLS_CERT=/etc/contract-broker/tls.crt
export CONTRACTBROKER_TLS_KEY=/etc/contract-broker/tls.key
contract_broker serve
```

The database tables are created or updated at start-up. `GET /health` answers 200 when the broker can read its store within 5 seconds and 503 when it cannot; it needs no sign-in and gives no details. `contract_broker health` asks it from this machine. The other options are listed in [code](code-broker.md#running).

| Option | Environment variable | Default |
|---|---|---|
| `--database-url` | `CONTRACTBROKER_DATABASE_URL` | required; prefer the variable, which other users cannot see |
| `--database-allow-unencrypted` | `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED` | `false`; `true` accepts a database address of another machine without TLS, see [database engines](usage-database.md#database-engines) |
| `--listen` | `CONTRACTBROKER_LISTEN` | `127.0.0.1:8080`; an IP address and a port, host names are refused |
| `--http-listen` | `CONTRACTBROKER_HTTP_LISTEN` | none (off); a further plain HTTP listener, accepted on `127.0.0.1` only (see [plain HTTP](#plain-http)) |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | `broker.crt` in the `tls` folder next to the settings file, when both files are there; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | `broker.key` in the same folder; PEM private key, not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## The certificate command

The broker serves HTTPS only and needs a certificate and a key. `contract_broker certificate` makes them; it needs no other tool.

```sh
contract_broker certificate [--name NAME]... [--days N] [--ca PATH] [--ca-key PATH] [--certificate PATH] [--key PATH] [--force]
```

- Names: a host name or an IP address, repeated for more (at most 20); the default is `localhost` and `127.0.0.1`. Add the name that other machines use, for example `--name broker.example.com`.
- Validity: `--days` is the validity of the server certificate, from 1 to 825, 365 by default. The authority lasts 3650 days. After the server certificate ends the broker stops at the next start: renew with `--force` and restart.
- Files: four, by default in the `tls` folder next to the settings file: `ca.crt` (the authority certificate: what clients trust), `ca.key` (its key, for the command only), `broker.crt` (the server certificate, followed by the chain of its authorities, which the listener sends whole so that browsers and AI clients accept it) and `broker.key` (its key). `serve` finds `broker.crt` and `broker.key` without a setting and never reads the authority. `--ca`, `--ca-key`, `--certificate` and `--key` name other files. The command stops, naming the file, when any of the four exists, unless `--force` is given. Both keys are created readable by their owner only (mode `0600` on Unix), and the command prints the paths, the names and the end dates, never a key.
- Renewal: `--force` replaces the server pair and keeps the authority while it is valid for longer than the new server certificate, so clients keep their `ca.crt`. When the authority cannot be kept (it ends too soon, or its files do not match), a new one is made and the report says that clients must take the new `ca.crt`. An authority that has expired or is expiring is re-issued with the same key and name.
- The authority is not limited to the names of the server certificate: whoever holds `ca.key` can sign a certificate for any name, and clients of `ca.crt` trust it, so keep it private (copy it away from the machine of the broker if you can). The server certificate is not a certificate authority. ECDSA P-256 keys. Nothing is added to a trust store.
- Check the broker from another terminal (`/health` needs no sign-in): `curl --cacert local-tls/ca.crt https://localhost:8080/health`. The listen address is an IP address: `localhost` is refused as a listen address.
- The browser warns until it trusts the authority (`ca.crt`): trust it in the browser, or accept the warning for this address only.
- The Maven plugin reaches this broker with `brokerUrl` set to `https://127.0.0.1:8080` and `caCertificate` set to `ca.crt`, the authority file (see [HTTPS and the CA file](usage-plugin.md#https-and-the-ca-file)).

## Starting with a double click

Running the executable with no arguments starts the launcher: the broker serves HTTPS on `127.0.0.1:8080` with a certificate generated on the machine, keeps the certificate and key in the `tls` folder next to the settings file, and opens the user interface in the default browser. The printed address carries a launch token that the set-up page sends in the `X-Setup-Token` header. The browser shows a certificate warning that the user accepts for this address only. On Windows a console window shows the output; on macOS a Terminal window does. macOS may require allowing the unsigned executable (not verified).

With no database configured, the set-up page asks for the host, port, database name, user and password, tests the connection and saves the settings to a local settings file. The database password is never shown again. A setting given by an environment variable overrides the file. The broker can also run with no database: it shows a warning, and every REST API and MCP call returns an error saying that no database is connected.

## HTTPS and certificates

- The main listener serves HTTPS only, on the address it is given, with every route. Without a certificate and key the start stops with a message that names `broker.crt`, `broker.key` and the command; plain HTTP is never the fallback.
- Giving only one of the certificate and the key refuses the start-up.
- The key file must not be readable by its group or by others on Unix; otherwise the broker refuses to start (`chmod 0400`, owned by the broker's user). Docker Desktop bind mounts may show other owners or modes, so this check may refuse a valid key: fix the owner and mode of the file.
- Only TLS 1.3 is accepted. Clients that cannot speak TLS 1.3 cannot connect. Client certificates are not used.
- The certificate and key are read at start-up. To renew them, replace the files and restart the broker, or reload them without a restart from the configuration page (an administrator action; there is no command-line reload yet; the route is `POST /api/v1/admin/certificates/reload`). A failed reload keeps the current certificate. There is no automatic watch of the files and no automatic issuance.
- At start-up the broker writes a warning when the certificate expires within 30 days; a certificate that has expired stops the start, with the command that renews it (`contract_broker certificate --force`).
- A connection has 10 seconds to finish its TLS handshake, and a client has 30 seconds to send the request headers (also while an idle kept connection waits for its next request). At most 1024 connections are open at once.
- Every HTTPS response carries `Strict-Transport-Security: max-age=31536000`: a browser that has seen it keeps using HTTPS for that site for a year after the last HTTPS response.
- The Maven plugin uses the JDK trust store. For a server signed by an internal certificate authority, set the plugin option `caCertificate` (or the environment variable `CONTRACTBROKER_CA_CERTIFICATE`) to the PEM or DER file of that authority; the file is trusted besides the JDK authorities, and without it only those are trusted.

## Plain HTTP

- Plain HTTP is off unless asked: `--http-listen` (`CONTRACTBROKER_HTTP_LISTEN`) adds a plain listener, and only the address `127.0.0.1` (with a port, for example `127.0.0.1:8081`) is accepted. `localhost`, `::1`, `0.0.0.0`, `::` and any network address stop the start with a message, whether they come from a flag, the environment or the settings file. It must differ from the main address.
- A connection from another machine is closed before any HTTP is read: nothing crosses a network in clear. The listener gives every route (pages, sign-in, REST, MCP) to the same machine, which can read the traffic anyway; programs of that machine can read passwords, session cookies and tokens sent this way.
- Host names: the plain listener and the launcher accept only the listener address by default. Behind a reverse proxy on the same machine that keeps the public Host name, an administrator lists that name in the accepted host names on the configuration page, which applies at once; any other Host name gets `403 forbidden_host`. The HTTPS listener applies the same rule to MCP clients: a broker reached over the network refuses them unless the name or address they use is one of the accepted host names, so add the name that other machines use before they connect.
- Trusted proxies: the registration limit and the per-address sign-in limit count attempts per client address. Behind a reverse proxy, list the proxy's address in `trusted_proxies` of the settings file (empty by default; edited on the configuration page, effective at the next start), so that the broker reads the client address from the forwarded address header; without it, every client behind the proxy shares one count.
- The session cookie is always marked `Secure`, also here; Safari may refuse it over plain HTTP (see [limitations](usage-limitations.md)).
- The double-click launcher stays HTTPS on loopback and has no plain listener.
- The container has no plain listener (see [container](#container)).

## Container

The image `ghcr.io/andrealorenzani/contract_broker` (once published) runs `contract_broker serve` on port 8443 with HTTPS. Build it locally with `docker build -t contract_broker .`.

The image declares a health check that runs `contract_broker health`, so the container engine marks a stuck broker as unhealthy. A certificate renewed on disk but not yet reloaded makes that check fail.

- The image holds no certificate, no key, no database address and no token. Mount a directory holding `tls.crt` and `tls.key` at `/run/contract-broker/tls`, read-only.
- The key must be readable by UID 65532 (the non-root user of the image) and by no other account, for example `chown 65532 tls.key` and `chmod 0400 tls.key` on the host.
- Without the mounted files the container stops at start-up and names the missing file and the command. It has no plain HTTP setting and never generates a certificate; make the pair with `contract_broker certificate --name <the name of the host> ...` and mount it.
- The image is built for `linux/amd64` only. Its base images are pinned by digest: a new base is taken only when the digest is changed on purpose.
- Renewal: replace the two files and restart the container.
- A release publishes the image with the version and `latest` tags. A new package may be private by default: its owner sets it public once in the package settings.

