// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The behaviour on each engine, with the creation of its database.

use std::time::{Duration, Instant};

use aws_sdk_dynamodb::config::{BehaviorVersion, Credentials, Region};
use contract_broker::{
    model::{DatabaseName, Engine},
    settings::{DatabaseConfig, DatabaseSettings, TlsRule},
    store::{
        AnyStore, DatabaseStatus, Store,
        kv::{
            AnyKv, CassandraBackend, CassandraOptions, DynamoBackend, KvBackend, KvStore,
            MemoryBackend, RedisBackend,
        },
        postgres::PoolSettings,
        provision,
    },
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, MySqlConnection, PgConnection};

use crate::{behaviour, containers, transactions};

/// The settings of a one-node Cassandra of the tests.
pub const CASSANDRA_ENV: [(&str, &str); 4] = [
    ("MAX_HEAP_SIZE", "512M"),
    ("HEAP_NEWSIZE", "128M"),
    // The node tells its clients where to find it: at the address of this machine.
    ("CASSANDRA_BROADCAST_RPC_ADDRESS", "127.0.0.1"),
    // A single node has no ring to wait for: it listens after about 6 s instead of 60 s.
    (
        "JVM_EXTRA_OPTS",
        "-Dcassandra.skip_wait_for_gossip_to_settle=0 -Dcassandra.ring_delay_ms=0",
    ),
];

/// The node gives a write 2 s and a conditional write 1 s, which a loaded test machine exceeds
/// without anything being wrong: both limits are raised, below the client's 30 s, so that the
/// outcome of the concurrent changes does not depend on the machine's speed.
const CASSANDRA_COMMAND: [&str; 3] = [
    "sh",
    "-c",
    "sed -i -e 's/^write_request_timeout:.*/write_request_timeout: 20000ms/' \
     -e 's/^cas_contention_timeout:.*/cas_contention_timeout: 15000ms/' \
     /etc/cassandra/cassandra.yaml && exec docker-entrypoint.sh cassandra -f",
];

fn pool() -> PoolSettings {
    PoolSettings {
        max_connections: 4,
        acquire_timeout: Duration::from_secs(30),
        ..PoolSettings::default()
    }
}

fn config(fields: Value) -> DatabaseConfig {
    let fields: DatabaseSettings = serde_json::from_value(fields).unwrap();
    fields.validate().unwrap();
    DatabaseConfig::Fields(Box::new(fields))
}

fn engine_of(store: &AnyStore) -> Engine {
    match store.database_status() {
        DatabaseStatus::Connected(info) => info.engine,
        DatabaseStatus::NotConnected { reason } => panic!("{reason}"),
    }
}

/// Opens until the server answers: a container accepts connections some time after its start.
async fn open_when_ready(config: &DatabaseConfig) -> AnyStore {
    let start = Instant::now();
    loop {
        match provision::open(config, pool()).await {
            Ok(store) => return store,
            Err(error) if start.elapsed() > Duration::from_secs(240) => panic!("{error}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(500)).await,
        }
    }
}

/// Creates the missing database, runs the behaviour, and finds the data again.
async fn conforms(config: &DatabaseConfig) {
    let store = open_when_ready(config).await;
    assert_eq!(Some(engine_of(&store)), config.engine());
    behaviour::run(&store).await;
    store.close().await;
    // The database exists now: it is used as it is.
    provision::test(config).await.unwrap();
    let again = provision::open(config, pool()).await.unwrap();
    behaviour::survived(&again).await;
    again.close().await;
}

/// Retention and what came with it, on a database that went through [`conforms`]. It empties the
/// histories, so it comes after every other look at them.
async fn retains(config: &DatabaseConfig) {
    let store = provision::open(config, pool()).await.unwrap();
    behaviour::retention(&store).await;
    store.close().await;
}

/// More records than one page of the database: every one is read.
async fn reads_every_page(backend: &impl KvBackend) {
    const RECORDS: usize = 501;
    for n in 0..RECORDS {
        let key = format!("{n:04}");
        backend.put("runs/paged", &key, vec![1]).await.unwrap();
    }
    assert_eq!(backend.list("runs/paged").await.unwrap().len(), RECORDS);
    assert_eq!(backend.keys("runs/paged").await.unwrap().len(), RECORDS);
}

async fn refused(config: &DatabaseConfig) -> String {
    match provision::open(config, pool()).await {
        Ok(_) => panic!("opened"),
        Err(error) => {
            assert!(!error.contains("secret-pw"), "{error}");
            error
        }
    }
}

// covers: REQ-062, REQ-064, REQ-065, REQ-069, REQ-070
#[tokio::test]
async fn memory_behaves_and_forgets() {
    transactions::run(&MemoryBackend::default()).await;
    let memory = config(json!({"engine": "memory"}));
    let store = provision::open(&memory, pool()).await.unwrap();
    behaviour::run(&store).await;
    behaviour::retention(&store).await;
    assert_eq!(engine_of(&store), Engine::Memory);
    provision::test(&memory).await.unwrap();
    let again = provision::open(&memory, pool()).await.unwrap();
    assert!(again.services().await.unwrap().is_empty());
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn sqlite_creates_its_file_and_behaves() {
    let folder = std::env::temp_dir().join(format!("cb-sqlite-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("broker.db");
    let fields = config(json!({"engine": "sqlite", "file": file}));
    provision::test(&fields).await.unwrap();
    assert!(!file.exists(), "a test creates nothing");
    conforms(&fields).await;
    assert!(file.exists());
    // The same file given as an address.
    let url = DatabaseConfig::Url(format!("sqlite://{}", file.display()).parse().unwrap());
    let store = provision::open(&url, pool()).await.unwrap();
    behaviour::survived(&store).await;
    store.close().await;
    retains(&fields).await;
    let missing = config(json!({"engine": "sqlite", "file": folder.join("none/broker.db")}));
    assert!(
        provision::test(&missing)
            .await
            .unwrap_err()
            .contains("folder")
    );
    assert!(refused(&missing).await.contains("folder"));
    std::fs::remove_dir_all(&folder).unwrap();
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn postgres_creates_the_database_or_names_the_missing_right() {
    let server = containers::start(
        "postgres",
        "17-alpine",
        5432,
        &[("POSTGRES_PASSWORD", "secret-pw")],
    );
    let fields = |user: &str, name: &str| {
        config(
            json!({"host": server.host, "port": server.port, "name": name,
                      "user": user, "password": "secret-pw"}),
        )
    };
    let main = fields("postgres", "contracts");
    open_when_ready(&fields("postgres", "postgres"))
        .await
        .close()
        .await;
    provision::test(&main).await.unwrap();
    conforms(&main).await;
    retains(&main).await;

    let url = format!(
        "postgres://postgres:secret-pw@{}:{}/postgres",
        server.host, server.port
    );
    let mut admin = PgConnection::connect(&url).await.unwrap();
    sqlx::query("CREATE ROLE clerk LOGIN PASSWORD 'secret-pw'")
        .execute(&mut admin)
        .await
        .unwrap();
    let poor = fields("clerk", "other");
    assert!(
        provision::test(&poor)
            .await
            .unwrap_err()
            .contains("CREATEDB")
    );
    assert!(refused(&poor).await.contains("CREATEDB"));
    let wrong = config(
        json!({"host": server.host, "port": server.port, "name": "x",
                              "user": "postgres", "password": "not-it"}),
    );
    assert!(provision::test(&wrong).await.is_err());
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn mysql_creates_the_database_or_names_the_missing_right() {
    let server = containers::start(
        "mysql",
        "9.7",
        3306,
        &[("MYSQL_ROOT_PASSWORD", "secret-pw")],
    );
    let fields = |user: &str, name: &str| {
        config(
            json!({"engine": "mysql", "host": server.host, "port": server.port,
                      "name": name, "user": user, "password": "secret-pw"}),
        )
    };
    let first = fields("root", "mysql");
    let start = Instant::now();
    while let Err(error) = provision::test(&first).await {
        assert!(start.elapsed() < Duration::from_secs(240), "{error}");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let main = fields("root", "contracts");
    provision::test(&main).await.unwrap();
    conforms(&main).await;

    let url = format!("mysql://root:secret-pw@{}:{}", server.host, server.port);
    let by_url = DatabaseConfig::Url(format!("{url}/contracts").parse().unwrap());
    let store = provision::open(&by_url, pool()).await.unwrap();
    behaviour::survived(&store).await;
    store.close().await;
    retains(&main).await;
    let mut admin = MySqlConnection::connect(&url).await.unwrap();
    for statement in [
        "CREATE USER 'clerk' IDENTIFIED BY 'secret-pw'",
        "GRANT SELECT ON contracts.* TO 'clerk'",
    ] {
        sqlx::query(AssertSqlSafe(statement.to_owned()))
            .execute(&mut admin)
            .await
            .unwrap();
    }
    assert!(refused(&fields("clerk", "other")).await.contains("CREATE"));
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn redis_behaves_in_its_namespace() {
    let server = containers::start("redis", "8-alpine", 6379, &[]);
    let fields = |name: &str| {
        config(
            json!({"engine": "redis", "host": server.host, "port": server.port,
                      "name": name}),
        )
    };
    conforms(&fields("contracts")).await;
    retains(&fields("contracts")).await;
    let url = format!("redis://{}:{}", server.host, server.port);
    let backend = RedisBackend::connect(url.as_str(), "tx").await.unwrap();
    transactions::run(&backend).await;
    // Another namespace of the same server is another database.
    let other = provision::open(&fields("other"), pool()).await.unwrap();
    assert!(other.services().await.unwrap().is_empty());
    let url = format!("redis://{}:{}", server.host, server.port);
    let by_url = DatabaseConfig::Url(url.parse().unwrap());
    let store = provision::open(&by_url, pool()).await.unwrap();
    assert!(store.services().await.unwrap().is_empty());
    let closed = DatabaseConfig::Url("redis://u:secret-pw@127.0.0.1:1".parse().unwrap());
    refused(&closed).await;
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn dynamodb_creates_its_table_and_behaves() {
    let server = containers::start("amazon/dynamodb-local", "latest", 8000, &[]);
    let endpoint = format!("http://{}:{}", server.host, server.port);
    // The broker itself takes credentials from the AWS default chain only; the test supplies
    // the made-up ones that DynamoDB Local accepts.
    let open = async || {
        let sdk = aws_sdk_dynamodb::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new("eu-west-1"))
            .endpoint_url(&endpoint)
            .credentials_provider(Credentials::new("test", "test", None, None, "test"))
            .build();
        let fields: DatabaseSettings = serde_json::from_value(
            json!({"engine": "dynamodb", "region": "eu-west-1", "name": "contracts"}),
        )
        .unwrap();
        let backend = DynamoBackend::connect(sdk, "contracts").await?;
        KvStore::new(AnyKv::Dynamo(Box::new(backend)), fields.info())
            .await
            .map(AnyStore::from)
    };
    let start = Instant::now();
    let store = loop {
        match open().await {
            Ok(store) => break store,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(120), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    behaviour::run(&store).await;
    behaviour::survived(&open().await.unwrap()).await;
    behaviour::retention(&store).await;
    let sdk = aws_sdk_dynamodb::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("eu-west-1"))
        .endpoint_url(&endpoint)
        .credentials_provider(Credentials::new("test", "test", None, None, "test"))
        .build();
    let backend = DynamoBackend::connect(sdk, "tx").await.unwrap();
    transactions::run(&backend).await;
    // covers: REQ-099
    reads_every_page(&backend).await;

    // With the default chain: it works where AWS credentials exist, and says what is missing
    // where they do not.
    let fields = config(json!({"engine": "dynamodb", "region": "eu-west-1",
                               "endpoint": endpoint, "name": "chain"}));
    if let Err(error) = provision::open(&fields, pool()).await {
        assert!(error.contains("AWS"), "{error}");
    }
}

// covers: REQ-062, REQ-063, REQ-069, REQ-070
#[tokio::test]
async fn cassandra_creates_its_keyspace_and_behaves() {
    let server = containers::start_with(
        "cassandra",
        "5.0",
        9042,
        &CASSANDRA_ENV,
        &[],
        &CASSANDRA_COMMAND,
    );
    let fields = config(json!({"engine": "cassandra", "name": "contracts",
        "contact_points": format!("{}:{}", server.host, server.port)}));
    conforms(&fields).await;
    retains(&fields).await;
    cassandra_moves_old_records(&format!("{}:{}", server.host, server.port)).await;
}

/// Records written by an earlier release, one partition per collection, are moved to the
/// partition of the transactions.
// covers: REQ-062
async fn cassandra_moves_old_records(node: &str) {
    let options = CassandraOptions {
        nodes: vec![node.to_owned()],
        login: None,
        tls: TlsRule::LocalOnly,
        keyspace: DatabaseName::new("older").unwrap(),
        replication_factor: 1,
        data_center: None,
    };
    let backend = CassandraBackend::connect(&options).await.unwrap();
    transactions::run(&backend).await;
    // covers: REQ-099
    reads_every_page(&backend).await;
    let session = scylla::client::session_builder::SessionBuilder::new()
        .known_node(node)
        .build()
        .await
        .unwrap();
    for (collection, key) in [("meta", "names"), ("runs/old", "1")] {
        session
            .query_unpaged(
                "INSERT INTO \"older\".kv (coll, key, value, version) VALUES (?, ?, ?, 7)",
                (collection, key, b"old".to_vec()),
            )
            .await
            .unwrap();
    }
    for _ in 0..2 {
        let moved = CassandraBackend::connect(&options).await.unwrap();
        moved.adopt_layout().await.unwrap();
        let item = moved.get("meta", "names").await.unwrap().unwrap();
        assert_eq!((item.value, item.version), (b"old".to_vec(), 7));
        assert_eq!(
            moved.list("runs/old").await.unwrap(),
            [("1".to_owned(), b"old".to_vec())]
        );
    }
    let left = session
        .query_unpaged("SELECT key FROM \"older\".kv WHERE coll = 'runs/old'", ())
        .await
        .unwrap()
        .into_rows_result()
        .unwrap();
    assert_eq!(left.rows_num(), 0);
}
