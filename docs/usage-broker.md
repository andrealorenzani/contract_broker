# Usage: broker

How to start the broker, its options, HTTPS and certificates, plain HTTP, the double-click start and the container. The [README](../README.md#usage) starts the broker in plain HTTP on `127.0.0.1`; this document holds every setting.

## Minimal start (plain HTTP on 127.0.0.1)

From the repository root, with the latest stable Rust installed, and with the database address of [database](usage-database.md) exported:

```sh
cargo build --release
export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
./target/release/contract_broker serve
```

Without a certificate and key the broker serves plain HTTP on `127.0.0.1:8080`, the default of `CONTRACTBROKER_LISTEN`. Leave it running and use another terminal for the next steps.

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
| `--http-listen` | `CONTRACTBROKER_HTTP_LISTEN` | none; a further plain HTTP address next to the HTTPS main listener, for team token calls and reads from other machines (see [plain HTTP](#plain-http)) |
| `--tls-cert` | `CONTRACTBROKER_TLS_CERT` | none; PEM certificate chain, leaf first |
| `--tls-key` | `CONTRACTBROKER_TLS_KEY` | none; PEM private key, not readable by group or others (`chmod 0400`) |
| `--body-limit` (bytes) | `CONTRACTBROKER_BODY_LIMIT` | 10485760 (10 MiB) |
| `--pool-size` | `CONTRACTBROKER_POOL_SIZE` | 10 |
| `--request-timeout` (seconds) | `CONTRACTBROKER_REQUEST_TIMEOUT` | 60 |

`RUST_LOG` changes the log level. Database statements are limited to 30 seconds.

## HTTPS on localhost

A local test over HTTPS needs a certificate. The broker never generates one; the double-click launcher is the only exception. Make a self-signed certificate for `localhost` and `127.0.0.1` with `openssl`, in a folder of your choice:

```sh
mkdir -p "$HOME/contract-broker-tls" && cd "$HOME/contract-broker-tls"
umask 077
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -keyout tls.key -out tls.crt -days 30 -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" \
  -addext "basicConstraints=critical,CA:TRUE"
```

Start the broker from the repository root (replace the path of the repository), with the database address exported as above:

```sh
cd /path/to/contract_broker
CONTRACTBROKER_LISTEN=127.0.0.1:8443 \
CONTRACTBROKER_TLS_CERT="$HOME/contract-broker-tls/tls.crt" \
CONTRACTBROKER_TLS_KEY="$HOME/contract-broker-tls/tls.key" \
./target/release/contract_broker serve
```

Check it from another terminal (`/health` needs no sign-in):

```sh
curl --cacert "$HOME/contract-broker-tls/tls.crt" https://localhost:8443/health
```

- The listen address is `127.0.0.1:8443`: `localhost` is refused as a listen address. The certificate names both `localhost` and `127.0.0.1`, so `https://localhost:8443` and `https://127.0.0.1:8443` both work with `--cacert`.
- The key must not be readable by others; `umask 077` creates it with mode `0600`.
- The browser shows a certificate warning, because the certificate is not issued by a known authority: accept it for this address only.
- The certificate lasts 30 days (`-days 30`). Make a new one with the same steps when it expires.
- The Maven plugin reaches this broker with `brokerUrl` set to `https://localhost:8443` and `caCertificate` set to `tls.crt` (see [HTTPS and the CA file](usage-plugin.md#https-and-the-ca-file)).

## Starting with a double click

Running the executable with no arguments starts the launcher: the broker serves HTTPS on `127.0.0.1:8080` with a certificate generated on the machine, keeps the certificate and key in the `tls` folder next to the settings file, and opens the user interface in the default browser. The printed address carries a launch token that the set-up page sends in the `X-Setup-Token` header. The browser shows a certificate warning that the user accepts for this address only. On Windows a console window shows the output; on macOS a Terminal window does. macOS may require allowing the unsigned executable (not verified).

With no database configured, the set-up page asks for the host, port, database name, user and password, tests the connection and saves the settings to a local settings file. The database password is never shown again. A setting given by an environment variable overrides the file. The broker can also run with no database: it shows a warning, and every REST API and MCP call returns an error saying that no database is connected.

## HTTPS and certificates

- With a certificate and a key the broker serves HTTPS only, on the address it is given. Without them it serves plain HTTP on the address it is given, which may be any address; see [plain HTTP](#plain-http).
- Giving only one of the certificate and the key refuses the start-up.
- The key file must not be readable by its group or by others on Unix; otherwise the broker refuses to start (`chmod 0400`, owned by the broker's user). Docker Desktop bind mounts may show other owners or modes, so this check may refuse a valid key: fix the owner and mode of the file.
- Only TLS 1.3 is accepted. Clients that cannot speak TLS 1.3 cannot connect. Client certificates are not used.
- The certificate and key are read at start-up. To renew them, replace the files and restart the broker, or reload them without a restart from the configuration page (an administrator action; there is no command-line reload yet). A failed reload keeps the current certificate. There is no automatic watch of the files and no automatic issuance.
- At start-up the broker writes a warning when the certificate expires within 30 days, and an error when it has expired; it still starts.
- A connection has 10 seconds to finish its TLS handshake, and a client has 30 seconds to send the request headers (also while an idle kept connection waits for its next request). At most 1024 connections are open at once.
- Every HTTPS response carries `Strict-Transport-Security: max-age=31536000`: a browser that has seen it keeps using HTTPS for that site for a year after the last HTTPS response.
- The Maven plugin uses the JDK trust store. For a server signed by an internal certificate authority, set the plugin option `caCertificate` (or the environment variable `CONTRACTBROKER_CA_CERTIFICATE`) to the PEM or DER file of that authority; the file is trusted besides the JDK authorities, and without it only those are trusted.

## Plain HTTP

- Without a certificate and key, the broker serves plain HTTP on its address, from any machine. A `--http-listen` address (`CONTRACTBROKER_HTTP_LISTEN`) adds a plain listener next to an HTTPS main listener, so that team token calls work over HTTP too. It must differ from the main address.
- Team write tokens and reads travel in clear: a team token sent over plain HTTP can be read on the network. The broker writes one warning line for each plain listener that accepts other machines.
- Host names: plain HTTP and the launcher accept only the listener address by default. Behind a reverse proxy that keeps the public Host name, an administrator lists that name in the accepted host names on the configuration page, which applies at once; any other Host name gets `403 forbidden_host`.
- A connection from the local machine gets every route. A connection from another machine gets only the team write tokens for services and the registration route, the REST reads (services, teams, endpoints, map, faults, history, status) and the MCP endpoint. Sign-in, passwords, accounts, the configuration page, the set-up and the session cookie are never served to it, so they never cross the network in clear.
- The double-click launcher stays HTTPS on loopback and has no plain listener.
- The container serves plain HTTP only when its two TLS variables are set empty (see [container](#container)).

## Container

The image `ghcr.io/andrealorenzani/contract_broker` (once published) runs `contract_broker serve` on port 8443 with HTTPS. Build it locally with `docker build -t contract_broker .`.

The image declares a health check that runs `contract_broker health`, so the container engine marks a stuck broker as unhealthy. A certificate renewed on disk but not yet reloaded makes that check fail.

- The image holds no certificate, no key, no database address and no token. Mount a directory holding `tls.crt` and `tls.key` at `/run/contract-broker/tls`, read-only.
- The key must be readable by UID 65532 (the non-root user of the image) and by no other account, for example `chown 65532 tls.key` and `chmod 0400 tls.key` on the host.
- Without the mounted files the container stops at start-up and names the missing file.
- With the two TLS variables set empty, the container serves plain HTTP instead and never generates a certificate (0.4.0; see [plain HTTP](#plain-http)).
- The image is built for `linux/amd64` only. Its base images are pinned by digest: a new base is taken only when the digest is changed on purpose.
- Renewal: replace the two files and restart the container.
- A release publishes the image with the version and `latest` tags. A new package may be private by default: its owner sets it public once in the package settings.

