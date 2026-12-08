# Usage: database

The broker keeps its data in one database that the operator chooses. The broker creates the tables at start-up, and creates the database itself when the account is allowed to. The [README](../README.md#usage) uses MySQL in Docker; the other engines are listed below.

## MySQL with Docker

Prerequisite: Docker. Start a MySQL 8 server that listens on the loopback address only:

```sh
docker run -d --name contract-broker-mysql -p 127.0.0.1:3306:3306 \
  -e MYSQL_ROOT_PASSWORD=change-me mysql:8
```

Give the server a few seconds to start. Then point the broker at it with the `root` account, which may create the `contract_broker` database. Replace `change-me` with the password you gave the container:

```sh
export CONTRACTBROKER_DATABASE_URL=mysql://root:change-me@127.0.0.1:3306/contract_broker
```

A MySQL server on the same machine (loopback) is reached without TLS. To remove the container and its data, run `docker rm -f contract-broker-mysql`.

## Database engines

The operator chooses the database on the set-up screen, or with the database address (`CONTRACTBROKER_DATABASE_URL`) for the forms below. Data survives a restart on every engine except memory.

| Engine | Address | Settings |
|---|---|---|
| PostgreSQL | `postgres://` or `postgresql://` | host, port (5432), database, user, password |
| MySQL | `mysql://` | host, port (3306), database, user, password |
| SQLite | `sqlite:` and the file path | file path; the folder must exist, the file is created if missing |
| Redis | `redis://` or `rediss://` | host, port (6379), key namespace, optional user and password |
| Cassandra | set-up screen or `config database set` | contact points (`host:port`), keyspace, replication factor (default one, for development), optional user and password |
| DynamoDB | set-up screen or `config database set` | region, optional endpoint URL (for DynamoDB Local; an address that is not loopback must use `https://`), table prefix; credentials only from the AWS default chain (environment, shared profile, or instance or task role) |
| Memory | set-up screen or `config database set` | none; nothing survives a restart; accepted only when the broker listens on a loopback address |

On the command line, `config database set` takes the same settings as options: `--engine`, `--host`, `--port`, `--name`, `--user`, `--file`, `--contact-points`, `--replication-factor`, `--data-center`, `--region`, `--endpoint` and `--allow-unencrypted`.

A database is created when it does not exist (PostgreSQL, MySQL, Cassandra and Redis; SQLite creates the file; DynamoDB creates the missing tables). The account must have the right to create it: otherwise the broker refuses the settings, names the missing right (for example `CREATEDB` in PostgreSQL), and saves nothing. An existing database is used as it is. Database names use letters, digits and underscore, start with a letter, and have at most 48 characters. Changing the engine or the database does not move existing data. Redis cluster is not supported.

### Database on another machine

A database address that reaches another machine must use TLS: a PostgreSQL address such as `postgres://user:password@host/database` needs TLS on the server when the host is not a loopback address. To use a database on another machine without TLS, opt out explicitly: start the broker with `--database-allow-unencrypted` or `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, or, for settings entered field by field, use the matching option of the set-up screen or `--allow-unencrypted` with `config database set`. The data then crosses the network unencrypted, and the operator takes that risk.

Upgrading from 0.2.0:

- An existing `CONTRACTBROKER_DATABASE_URL` that points to a PostgreSQL server on another machine without TLS needs `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`, or TLS on the server, to keep working.
- A settings file written by 0.2.0 that points to a remote PostgreSQL without TLS needs `allow_unencrypted` set to `true`.

Cassandra nodes must advertise an address that the broker can reach: set `broadcast_rpc_address` in the configuration of each node to that address.

