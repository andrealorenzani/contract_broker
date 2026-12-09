# Code: module architecture

How the modules of the broker and of the build plugins depend on each other and how a request
travels through them. Every box is a real module (`src/<name>.rs` or `src/<name>/`, Java module
under `java/`); the edges are the `crate::` paths outside the test code (single-line `use`, multi-line
`use crate::{...}` blocks and inline `crate::x::f()` calls).

## Broker: module dependencies

The layers, from the process entry to the storage. `main.rs` only parses the command line and
calls `app::run`.

```mermaid
graph TD
  main[main.rs] --> app
  app --> launcher
  app --> admin
  app --> control
  app --> api
  app --> transport
  app --> health
  app --> settings
  app --> store
  launcher --> api
  launcher --> control
  launcher --> transport
  admin --> control
  admin --> auth
  admin --> account
  api --> web
  api --> mcp
  api --> health
  api --> session
  api --> auth
  api --> resolve
  api --> definitions
  api --> map
  api --> control
  api --> throttle
  api --> store
  api --> retention
  api --> document
  api --> swagger
  app --> retention
  launcher --> retention
  retention --> store
  web --> verification
  store --> verification
  web --> ui
  web --> session
  web --> rights
  web --> splash
  web --> map
  ui --> splash
  ui --> rights
  mcp --> session
  session --> auth
  session --> rights
  auth --> store
  resolve --> store
  control --> settings
  control --> store
  control --> transport
  settings --> config
  settings --> store
  settings --> transport
  transport --> config
  transport --> error
  store --> map
  store --> settings
  store --> transport
  health --> transport
  store --> throttle
  store --> model
```

The graph leaves out `model` and `error`, which almost every module uses, and a few
secondary edges; the complete list (from the `use crate::` lines outside the tests):

| Module | Uses |
|---|---|
| `account` | model |
| `admin` | account, auth, config, control, map, model, settings, store |
| `api` (with `api/`) | account, auth, config, control, definitions, document, error, health, map, mcp, model, resolve, retention, rights, session, settings, store, swagger, throttle, transport, web |
| `app` | account, admin, api, config, control, health, launcher, model, retention, settings, store, transport |
| `auth` | error, model, store |
| `config` | model, settings |
| `control` | app, auth, error, model, settings, store, transport |
| `definitions` | model |
| `error` | account, definitions, model, settings, store |
| `health` | api, store, transport |
| `launcher` | api, app, config, control, retention, settings, store, transport |
| `retention` | store |
| `verification` | model, store |
| `map` | definitions, model |
| `mcp` | api, error, session, store |
| `resolve` | error, model, store |
| `rights` | model |
| `session` | auth, error, model, rights, store |
| `settings` (with `settings/`) | config, model, store, transport |
| `store` (with `store/`) | definitions, map, model, settings, throttle, transport, verification |
| `transport` (with `transport/`) | config, error, mcp, settings |
| `ui` | api, model, rights, session, splash, store, web |
| `web` (with `web/service`) | api, error, map, model, rights, session, splash, store, ui, verification |
| `document`, `model`, `splash`, `swagger`, `throttle` | nothing |

Cycles that exist on purpose: `api` with `web`, `health` and `mcp` (their handlers share
`AppState`); `ui` with `web` (menu and page helpers); `app` with `control` and `launcher` (the
set-up runs `app::bootstrap` on a new database; the launcher returns `app::AppError`); `settings`, `store` and `transport`
(settings name the database and the certificate; `store::provision` and `transport` read the
settings types; `store::kv::redis`, `store::kv::cassandra` and `health` take the TLS
`transport::crypto_provider`); `transport` with `mcp` (the Host check of the network listener
applies only to `mcp::PATH`).

## Broker: storage

```mermaid
graph LR
  Backend["store::backend::Backend<br/>(none until a database is set)"] --> AnyStore["store::engine::AnyStore"]
  AnyStore --> Pg["store::postgres::PgStore"]
  AnyStore --> My["store::mysql::MySqlStore"]
  AnyStore --> Lite["store::sqlite::SqliteStore"]
  AnyStore --> Kv["store::kv::KvStore&lt;AnyKv&gt;"]
  My -. "include!" .-> Common["store/sql_common.rs<br/>+ sql_common/*.rs, one per trait"]
  Lite -. "include!" .-> Common
  Kv -. "one trait per file" .-> KvParts["kv/store/{contracts, admin, account,<br/>interactions, history}.rs"]
  Kv --> Mem["kv::memory"]
  Kv --> Redis["kv::redis"]
  Kv --> Dyn["kv::dynamodb"]
  Kv --> Cas["kv::cassandra"]
  Provision["store::provision::open"] --> AnyStore
```

Every engine implements the same traits of `store`: `Store` (contracts, deployments,
verifications), `AdminStore` (teams, tokens, assignment), `AccountStore` (users and sessions),
`MapStore`, `HistoryStore`, `SecurityStore` (limits and audit) and `RetentionStore`; `Broker` is all of them.
`Backend` forwards every trait call (`forward!`) to the store of the moment, so the set-up page
can replace the database while the service runs. MySQL and SQLite share one text,
`sql_common.rs`, included in both modules with its per-trait files (`sql_common/shared.rs` holds
the methods the traits share); each dialect file defines `Db`, `SqlStore` and its SQL constants.
`kv/store.rs` keeps the records and the shared methods of `KvStore`, its child modules one trait
each; `SecurityStore` and `RetentionStore` of the key-value engines are in `kv/security.rs` and
`kv/retention.rs`.

## Broker: a request from the network to the database

```mermaid
sequenceDiagram
  participant C as Client (plugin, browser, MCP)
  participant T as transport::serve_with
  participant R as api::router layers
  participant H as handler (api, web, ui, mcp)
  participant S as session / auth / rights
  participant B as store (Backend, AnyStore)
  C->>T: TCP connection
  T->>T: free slot (Semaphore), TLS 1.3 handshake, plain only from 127.0.0.1
  T->>R: HTTP/1 request with the peer address
  R->>R: log, timeout, require_database, Host check (plain and launcher)
  R->>H: route
  H->>S: token (writes) or session + CSRF + right (pages and admin routes)
  S->>B: token or session lookup
  H->>B: read or write (the store re-checks the owner inside the write)
  B-->>H: records or StoreError
  H-->>C: JSON, HTML page or ApiError
```

The publication of a contract: `api::publish` reads the body only after the token check
(`read_body`, limit), `definitions::check_openapi` or `check_clients` validates it, and
`Store::publish` stores it; `resolve` and `map` turn stored documents into the answers of the
resolve, consumers, map and impact routes.

## Broker: tasks and shared state

```mermaid
graph TD
  Main["tokio runtime (multi-thread)"] --> Serve["transport::serve_with<br/>accept loop, one per listener"]
  Serve -->|"JoinSet::spawn"| Conn["one task per connection<br/>(slot of a Semaphore)"]
  Conn -->|"spawn_blocking<br/>(account::Passwords permit)"| Argon["Argon2 hashing"]
  Signal["app::shutdown_signal"] -->|"watch channel (two listeners)"| Serve
  Serve -->|"GracefulShutdown, drain timeout"| Conn
  Conn --> State["AppState: Arc store, Passwords,<br/>RuntimeSettings, Control"]
  State --> BackendLock["Backend: RwLock of the current store"]
  State --> Certs["transport::certificate: RwLock of the served pair"]
  State --> Hosts["transport::hosts::HostNames: RwLock"]
  Main -->|"tokio::spawn, aborted on drop"| Retention["retention::spawn<br/>retention::repeat (hourly pass)"]
  Retention --> BackendLock
```

Besides the listeners and their connections one background task runs: the retention pass
(`retention::spawn`, started by `app` and `launcher`; it does nothing while retention is off or
no database is set, and stops when its `Running` guard is dropped). The start-up clean-up
(`control::clean`) runs once before the listeners open, and settings changes are serialised
by a `tokio::sync::Mutex` inside `Control`.

## Maven and Gradle plugins: module dependencies

```mermaid
graph TD
  plugin[contract-maven-plugin] --> runner[contract-runner]
  gradle[contract-gradle-plugin] --> runner
  marker[contract-gradle-marker] --> gradle
  runner --> analysis[contract-analysis]
  runner --> client[contract-broker-client]
  runner --> core[contract-core]
  analysis --> annotations[contract-annotations]
  analysis --> core
  analysis --> annotations
  client --> core
```

## The publish and verify flow

```mermaid
graph LR
  Mojo["PublishMojo / VerifyMojo (Maven)<br/>PublishTask / VerifyTask (Gradle)"] --> Runner["PublishRunner / VerifyRunner"]
  Runner --> Analyzer["analysis: ProjectAnalyzer"]
  Analyzer --> Endpoints["EndpointExtractor<br/>(controllers, Camel REST)"]
  Analyzer --> Clients["clients: ClientAnalyzer<br/>(Engine interpreter, library models, XmlRoutes, YamlRoutes)"]
  Runner --> Client["broker-client: BrokerClient<br/>(BrokerAddress, TrustedCertificates)"]
  Runner --> Check["core: ContractValidator,<br/>SchemaCompatibility, Report"]
  Client -->|"HTTPS, team token"| Broker["broker REST API"]
```

`publish` analyses the project and sends the endpoint document and the client definition;
`verify` analyses, reads the counterparts from the broker (or a declared external file) and
compares them with `ContractValidator`, then reports by severity and mode.
