# Business: database engines (0.3.0)

The broker keeps all its data in the database the operator chooses, not in PostgreSQL only. The database is asked when the broker starts (set-up screen, REQ-047) and, once connected, the broker uses the database if it exists or creates it.

## Requirements

- REQ-062 (implemented): The broker stores all its data in one of six database engines chosen by the operator: MySQL, PostgreSQL, Cassandra, DynamoDB, Redis or SQLite (a file), or in the in-memory store of REQ-064. The choice is made on the set-up screen or on the command line (REQ-047, REQ-050) and takes effect as REQ-051 says. Data survives a restart on every database engine; only the in-memory store loses it (this extends REQ-005, which names PostgreSQL only). DynamoDB is reached only through the AWS default credential chain (environment, shared profile, or instance or task role); the broker stores no cloud secret, and the set-up screen asks the region and an optional endpoint URL.
- REQ-063 (implemented): When the broker is connected to the database, it checks whether the database exists: if it does, the broker uses it; if not, the broker creates it. The database is the engine's own unit: a database or schema for MySQL, PostgreSQL and SQLite, a keyspace for Cassandra, a set of tables for DynamoDB, a key namespace for Redis. If the operator's account may not create it, the broker refuses the connection with a clear message and stays without a database (REQ-049).
- REQ-064 (implemented): The operator can choose memory as one more store, with no database server: the broker works fully, and nothing survives a restart. The memory store is refused when any listen address of the broker is other than loopback (the HTTPS listener counts too): a shared server must use a stored engine (REQ-062). Until the operator chooses a store, the broker is in the no-database state and refuses API and MCP calls (REQ-049). The option is labelled "memory (no database server)" on the set-up screen.
- REQ-071 (implemented): A database address that reaches another machine must use TLS. The operator may opt out explicitly: for a database address, with the flag `--database-allow-unencrypted` or the variable `CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true`; for settings entered field by field, with the matching option of the set-up screen or of `config database set`. A loopback address is not affected.

## Decisions

- Six engines in 0.3.0, as the user asked ("all the major databases"). "Sqllight" in the request is read as SQLite (assumption).
- The in-memory store is one more choice at start-up, next to the six engines; the refusal of REQ-049 stays for the state where nothing is chosen (user answer).
- Changing the engine or the database does not move existing data to the new place (assumption, out of scope).
- DynamoDB credentials (user answer): only the AWS default credential chain; the broker stores no cloud secret. The set-up screen asks the region and an optional endpoint URL (REQ-062).
- Memory store refused when any listen address is non-loopback (user answer; the HTTPS listener counts as a listener; the remote plain HTTP address is removed at 0.6.1): a shared server must use a stored engine (REQ-064).
- Remote database without TLS only by explicit opt-out (user request, REQ-071).

## Known limitations

- Each engine has its own limits and its own server: the operator runs and backs up the database server. Redis durability depends on how the Redis server is configured.
- Only the in-memory store loses its data at restart.
- The in-memory store cannot serve several clients: it works only when every listen address is loopback.
- DynamoDB access depends on the AWS credentials the operator provides outside the broker.
- A remote database reached with the opt-out of REQ-071 sends its data without encryption on the network; the operator takes that risk.

## Requirements (1.1.0)

- REQ-174 (implemented): A DynamoDB endpoint that is not a loopback address must use HTTPS, as REQ-071 requires for every remote database; a plain HTTP endpoint of that kind is refused at set-up and at start-up unless the operator uses the REQ-071 opt-out. Accepted when a test refuses a plain non-loopback DynamoDB endpoint without the opt-out, accepts it with the opt-out, and accepts a loopback one.
- REQ-178 (implemented): The broker can be built with only the database engines it needs, chosen with cargo features; the default build includes every engine, as the release executables do. Accepted when a build with one engine feature compiles, and the default build still offers every engine.

## Decisions (1.1.0)

- The DynamoDB endpoint follows REQ-071 with its opt-out (MINOR); the open item of 0.3.0 is closed by this rule.
