# Usage: local stack

This guide starts the broker, a MySQL database and a certificate for local use on one machine, with Docker Compose. Everything is configured by the file `deploy/local-stack/compose.yaml` of the repository. No setting and no private key is stored in the repository: the certificates are made on the first start, inside Docker volumes.

The stack has two services that run all the time and four helpers that run once and stop:

| Service | What it does |
|---|---|
| `mysql` | MySQL, the latest version (`mysql:latest`). It creates the database and the user of the broker, and it serves TLS with the certificate of the name `mysql`. It is not published to the machine. |
| `broker` | The broker, from the container image `ghcr.io/andrealorenzani/contract_broker`. It serves HTTPS on `127.0.0.1:8443` only, and it checks the certificate of MySQL. |
| `tls-volume` | A helper that gives the certificate volume to the account of the broker. |
| `certificate` | Makes the certificate authority and the broker's server certificate, once per start (see below). |
| `certificate-mysql` | Makes the MySQL server certificate, for the name `mysql`, from the same authority. |
| `mysql-tls` | Copies the authority and the MySQL certificate to the volume of MySQL, for the account of MySQL. |

## Prerequisites

- Docker with Docker Compose v2 (`docker compose version`).
- The `deploy/local-stack/` folder of the repository (a clone, or the folder downloaded from the repository).

## Steps

1. Go to the folder and make the settings file:

   ```sh
   cd deploy/local-stack
   cp .env.example .env
   ```

2. Open `.env` and change `MYSQL_ROOT_PASSWORD` and `MYSQL_PASSWORD`. Use letters and digits only: the database address of the broker is built from the password, and a symbol such as `@` or `/` breaks it.

3. Start the stack:

   ```sh
   docker compose up -d
   ```

   The first start makes the certificate authority, the broker's certificate and the MySQL certificate, then starts MySQL and, when MySQL answers, the broker. Check it with `docker compose ps` (the `mysql` and `broker` services must be running) and `docker compose logs broker`.

4. Copy the certificate authority of the stack to the machine. The clients trust this file (`ca.crt`):

   ```sh
   docker run --rm -v contract-broker-local_tls:/tls:ro busybox cat /tls/ca.crt > ca.crt
   ```

   The volume name starts with the project name `contract-broker-local` (the first line of `compose.yaml`); `docker volume ls` shows it.

5. Check the broker with the authority:

   ```sh
   curl --cacert ca.crt https://localhost:8443/health
   ```

6. Open `https://localhost:8443` in the browser. To avoid the warning, import `ca.crt` into the browser or the system trust store. Then follow [Configuration](usage-configuration.md): the first sign-in, the first password, a team and its token.

7. Point the Maven plugin at the stack: `brokerUrl` is `https://localhost:8443`, and `caCertificate` is the path of `ca.crt` (see [Maven plugin](usage-plugin.md)).

## What the certificates are

The `certificate` service runs the broker's own command `contract_broker certificate` with these options: the authority file `ca.crt` and its key `ca.key`, the server certificate `tls.crt` with its chain, the server key `tls.key`, and the names `localhost`, `127.0.0.1` and `broker`.

- The authority is kept while it is valid, so a client that trusts `ca.crt` keeps working after each `docker compose up`.
- The server certificate is made again at each start (`--force`), so it never expires on a long-running machine.
- The broker reads `tls.crt` and `tls.key` from the volume, read-only. The volume belongs to the user of the broker (65532), and the key is readable by that user only.
- `certificate-mysql` makes `mysql.crt` and `mysql.key` for the name `mysql` from the same authority. `mysql-tls` copies `ca.crt`, `mysql.crt` and `mysql.key` to a volume that only MySQL reads (the account 999), so MySQL never gets the authority key.
- `ca.key` stays in the volume. Anyone who can read the volume can make certificates the clients trust, so keep the volume to this machine.

## How the broker checks MySQL

The broker's database address has `ssl-ca=/run/contract-broker/tls/ca.crt`: the broker trusts the authority of the stack for the database. The identity check stays on, so the certificate of MySQL must carry the name `mysql`, which the address uses. MySQL runs with `--require-secure-transport=ON`, so a connection without TLS is refused.

## Limits

- **Not run end to end.** The compose file, the images it names and the database connection between `broker` and `mysql` have not been started together. Treat the first start as a test: check `docker compose ps` and `docker compose logs broker`, and report what fails.
- The stack is for one developer machine. It has no backups and no high availability.
- The MySQL image is `mysql:latest`, so a new start may pull a newer MySQL. Pin a tag in `compose.yaml` if one version must stay.

To remove the stack and keep the data, run `docker compose down`. To remove the data too, run `docker compose down -v`: the authority is then made again, and every client must take the new `ca.crt`.

## Settings

Set in `.env`; the values shown are the defaults.

| Setting | Default | Meaning |
|---|---|---|
| `MYSQL_ROOT_PASSWORD` | none, required | the password of the MySQL root account |
| `MYSQL_PASSWORD` | none, required | the password of the broker's database user |
| `MYSQL_DATABASE` | `contract_broker` | the database the broker uses |
| `MYSQL_USER` | `broker` | the database user of the broker |
| `BROKER_PORT` | `8443` | the port on `127.0.0.1` |
| `BROKER_IMAGE` | `ghcr.io/andrealorenzani/contract_broker:latest` | the broker image; pin a version tag to stay on one release |

The broker gets its database address from the variable `CONTRACTBROKER_DATABASE_URL`, which the file sets from the settings above. The certificate paths and the listen address are set by the container image.
