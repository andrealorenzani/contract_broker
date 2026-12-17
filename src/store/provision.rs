// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Opens the database of a configuration: uses it when it exists and creates it otherwise.
//! Error texts never hold the password or the address that carried it.

#[cfg(any(feature = "postgres", feature = "mysql"))]
use std::str::FromStr;
use std::{future::Future, time::Duration};

#[cfg(feature = "dynamodb")]
use aws_sdk_dynamodb::{
    config::{
        ConfigBag, Intercept, RuntimeComponents, interceptors::BeforeTransmitInterceptorContextRef,
    },
    error::BoxError,
};
#[cfg(feature = "redis")]
use redis::{ConnectionAddr, IntoConnectionInfo, RedisConnectionInfo};
#[cfg(feature = "mysql")]
use sqlx::mysql::{MySqlConnectOptions, MySqlSslMode};
#[cfg(feature = "postgres")]
use sqlx::postgres::{PgConnectOptions, PgSslMode};
#[cfg(any(feature = "postgres", feature = "mysql"))]
use sqlx::{ConnectOptions, Connection};

#[cfg(feature = "sql")]
use super::StoreError;
#[cfg(feature = "dynamodb")]
use super::kv::DynamoBackend;
#[cfg(feature = "redis")]
use super::kv::RedisBackend;
#[cfg(feature = "cassandra")]
use super::kv::{CassandraBackend, CassandraOptions};
#[cfg(feature = "mysql")]
use super::mysql::MySqlStore;
#[cfg(feature = "postgres")]
use super::postgres::PgStore;
#[cfg(feature = "sqlite")]
use super::sqlite::SqliteStore;
use super::{
    AnyStore, DatabaseInfo, PoolSettings,
    kv::{AnyKv, KvStore, MemoryBackend},
};
#[cfg(any(feature = "sqlite", feature = "redis"))]
use crate::settings::database_address;
#[cfg(any(
    feature = "postgres",
    feature = "mysql",
    feature = "redis",
    feature = "dynamodb"
))]
use crate::settings::{TlsRule, tls_rule};
#[cfg(any(feature = "cassandra", feature = "dynamodb"))]
use crate::{model::DatabaseName, settings::DatabaseSettings};
use crate::{model::Engine, settings::DatabaseConfig};
#[cfg(feature = "sqlite")]
use std::path::Path;

/// Longest connection test.
const TEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest connection and preparation, table or keyspace creation included.
const OPEN_TIMEOUT: Duration = Duration::from_secs(60);

fn invalid_url() -> String {
    "invalid database URL".to_owned()
}

/// Removes the secrets of the configuration from an error text.
fn without_secrets(config: &DatabaseConfig, mut text: String) -> String {
    let secrets: Vec<&str> = match config {
        DatabaseConfig::Fields(fields) => vec![&fields.password],
        DatabaseConfig::Url(url) | DatabaseConfig::UnencryptedUrl(url) => {
            let password = url
                .0
                .split_once("://")
                .and_then(|(_, rest)| rest.rsplit_once('@'))
                .and_then(|(login, _)| login.split_once(':'))
                .map_or("", |(_, password)| password);
            vec![&url.0, password]
        }
    };
    for secret in secrets.into_iter().filter(|secret| !secret.is_empty()) {
        text = text.replace(secret, "<hidden>");
    }
    text
}

/// How a database on another machine is reached by an address without TLS.
const OPT_OUT: &str = "--database-allow-unencrypted or \
                       CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true";

#[cfg(feature = "postgres")]
/// The `hostaddr` that PostgreSQL connects to instead of the host: of the URL, else of the
/// environment. The driver has no getter for it.
fn host_address(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .and_then(|url| {
            url.query_pairs()
                .filter(|(key, _)| key == "hostaddr")
                .map(|(_, value)| value.into_owned())
                .last()
        })
        .or_else(|| std::env::var("PGHOSTADDR").ok())
}

#[cfg(feature = "postgres")]
/// The options of a PostgreSQL URL: TLS with a verified certificate and name whenever the
/// server that is really contacted is on another machine, whatever the URL asks.
fn postgres_url(url: &str) -> Result<PgConnectOptions, String> {
    let options = PgConnectOptions::from_str(url).map_err(|_| invalid_url())?;
    let host = options.get_host();
    let address = host_address(url);
    let local = options.get_socket().is_some()
        || host.starts_with('/')
        || tls_rule([address.as_deref().unwrap_or(host)], false) != TlsRule::Required;
    Ok(if local {
        options
    } else {
        options.ssl_mode(PgSslMode::VerifyFull)
    })
}

#[cfg(feature = "mysql")]
/// The same for MySQL.
fn mysql_url(url: &str) -> Result<MySqlConnectOptions, String> {
    let options = MySqlConnectOptions::from_str(url).map_err(|_| invalid_url())?;
    let local = options.get_socket().is_some()
        || tls_rule([options.get_host()], false) != TlsRule::Required;
    Ok(if local {
        options
    } else {
        options.ssl_mode(MySqlSslMode::VerifyIdentity)
    })
}

#[cfg(feature = "redis")]
/// Refuses a Redis URL that would reach another machine in clear or without checking its
/// certificate. The scheme chooses TLS, so it is not changed silently.
fn check_redis_url(url: &str) -> Result<(), String> {
    match url
        .into_connection_info()
        .map_err(|_| invalid_url())?
        .addr()
    {
        ConnectionAddr::Tcp(host, _) if tls_rule([host.as_str()], false) == TlsRule::Required => {
            Err(format!(
                "a Redis server on another machine needs TLS: use rediss://, or allow a plain \
             connection with {OPT_OUT}"
            ))
        }
        ConnectionAddr::TcpTls {
            host,
            insecure: true,
            ..
        } if tls_rule([host.as_str()], false) == TlsRule::Required => Err(
            "the certificate of a Redis server on another machine is always verified: remove \
             #insecure"
                .to_owned(),
        ),
        _ => Ok(()),
    }
}

#[cfg(feature = "postgres")]
fn postgres_options(config: &DatabaseConfig) -> Result<PgConnectOptions, String> {
    Ok(match config {
        DatabaseConfig::Url(url) => postgres_url(&url.0)?,
        DatabaseConfig::UnencryptedUrl(url) => {
            PgConnectOptions::from_str(&url.0).map_err(|_| invalid_url())?
        }
        DatabaseConfig::Fields(fields) => {
            // Built field by field, never by joining a URL.
            let options = PgConnectOptions::new_without_pgpass()
                .host(&fields.host)
                .port(fields.port())
                .database(&fields.name)
                .username(&fields.user)
                .password(&fields.password);
            if fields.requires_tls() {
                options.ssl_mode(PgSslMode::VerifyFull)
            } else {
                options.ssl_mode(PgSslMode::Prefer)
            }
        }
    })
}

#[cfg(feature = "mysql")]
fn mysql_options(config: &DatabaseConfig) -> Result<MySqlConnectOptions, String> {
    Ok(match config {
        DatabaseConfig::Url(url) => mysql_url(&url.0)?,
        DatabaseConfig::UnencryptedUrl(url) => {
            MySqlConnectOptions::from_str(&url.0).map_err(|_| invalid_url())?
        }
        DatabaseConfig::Fields(fields) => MySqlConnectOptions::new()
            .host(&fields.host)
            .port(fields.port())
            .database(&fields.name)
            .username(&fields.user)
            .password(&fields.password)
            .ssl_mode(if fields.requires_tls() {
                MySqlSslMode::VerifyIdentity
            } else {
                MySqlSslMode::Preferred
            }),
    })
}

#[cfg(feature = "sqlite")]
fn sqlite_file(config: &DatabaseConfig) -> Result<&Path, String> {
    match config {
        DatabaseConfig::Url(url) | DatabaseConfig::UnencryptedUrl(url) => {
            database_address::sqlite_file(&url.0).map(Path::new)
        }
        DatabaseConfig::Fields(fields) => Some(Path::new(&fields.file)),
    }
    .ok_or_else(invalid_url)
}

#[cfg(feature = "redis")]
async fn redis_backend(config: &DatabaseConfig) -> Result<RedisBackend, String> {
    let backend = match config {
        DatabaseConfig::Url(url) | DatabaseConfig::UnencryptedUrl(url) => {
            if matches!(config, DatabaseConfig::Url(_)) {
                check_redis_url(&url.0)?;
            }
            RedisBackend::connect(url.0.as_str(), database_address::URL_NAMESPACE).await
        }
        DatabaseConfig::Fields(fields) => {
            let (host, port) = (fields.host.clone(), fields.port());
            let address = if fields.requires_tls() {
                ConnectionAddr::TcpTls {
                    host,
                    port,
                    insecure: false,
                    tls_params: None,
                }
            } else {
                ConnectionAddr::Tcp(host, port)
            };
            let mut login = RedisConnectionInfo::default();
            if !fields.user.is_empty() {
                login = login.set_username(&fields.user);
            }
            if !fields.password.is_empty() {
                login = login.set_password(&fields.password);
            }
            let info = address
                .into_connection_info()
                .map_err(|_| invalid_url())?
                .set_redis_settings(login);
            RedisBackend::connect(info, &fields.name).await
        }
    };
    backend.map_err(|error| error.to_string())
}

#[cfg(any(feature = "cassandra", feature = "dynamodb"))]
fn fields_of(config: &DatabaseConfig) -> Result<&DatabaseSettings, String> {
    match config {
        DatabaseConfig::Fields(fields) => Ok(fields),
        DatabaseConfig::Url(_) | DatabaseConfig::UnencryptedUrl(_) => Err(invalid_url()),
    }
}

#[cfg(any(feature = "cassandra", feature = "dynamodb"))]
fn name_of(value: &str) -> Result<DatabaseName, String> {
    DatabaseName::new(value).map_err(|error| error.to_string())
}

#[cfg(feature = "cassandra")]
fn cassandra_options(fields: &DatabaseSettings) -> Result<CassandraOptions, String> {
    Ok(CassandraOptions {
        nodes: fields.nodes(),
        login: (!fields.user.is_empty()).then(|| (fields.user.clone(), fields.password.clone())),
        tls: fields.tls_rule(),
        keyspace: name_of(&fields.name)?,
        replication_factor: fields.replication_factor.unwrap_or(1),
        data_center: Some(fields.data_center.clone()).filter(|c| !c.is_empty()),
    })
}

#[cfg(feature = "dynamodb")]
/// Whether the request address is plain HTTP to another machine.
fn is_remote_plain(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| {
        url.scheme() == "http"
            && tls_rule([url.host_str().unwrap_or_default()], false) == TlsRule::Required
    })
}

#[cfg(feature = "dynamodb")]
/// Stops every DynamoDB request that would leave the machine without TLS. The endpoint field is
/// checked when it is saved; the AWS environment and profile can give another one.
#[derive(Debug)]
struct EncryptedOnly;

#[cfg(feature = "dynamodb")]
impl Intercept for EncryptedOnly {
    fn name(&self) -> &'static str {
        "EncryptedOnly"
    }

    fn read_before_transmit(
        &self,
        context: &BeforeTransmitInterceptorContextRef<'_>,
        _components: &RuntimeComponents,
        _config: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if is_remote_plain(context.request().uri()) {
            return Err("plain HTTP to another machine is not allowed".into());
        }
        Ok(())
    }
}

#[cfg(feature = "dynamodb")]
fn encrypted_only(config: aws_sdk_dynamodb::Config) -> aws_sdk_dynamodb::Config {
    config.to_builder().interceptor(EncryptedOnly).build()
}

#[cfg(feature = "dynamodb")]
async fn dynamo_backend(fields: &DatabaseSettings) -> Result<DynamoBackend, String> {
    fields.check_endpoint().map_err(|error| error.to_string())?;
    let endpoint = Some(fields.endpoint.as_str()).filter(|e| !e.is_empty());
    let config = DynamoBackend::default_config(&fields.region, endpoint).await;
    let prefix = name_of(&fields.name)?;
    let config = if fields.allow_unencrypted {
        config
    } else {
        encrypted_only(config)
    };
    DynamoBackend::connect(config, prefix.as_str())
        .await
        .map_err(|error| error.to_string())
}

async fn key_value(backend: AnyKv, info: DatabaseInfo) -> Result<AnyStore, String> {
    KvStore::new(backend, info)
        .await
        .map(AnyStore::from)
        .map_err(|error| error.to_string())
}

async fn open_engine(
    config: &DatabaseConfig,
    engine: Engine,
    pool: PoolSettings,
) -> Result<AnyStore, String> {
    let info = config.info().ok_or_else(invalid_url)?;
    #[cfg(feature = "sql")]
    let text = |error: StoreError| error.to_string();
    // Only the SQL engines have a pool.
    #[cfg(not(feature = "sql"))]
    let _ = pool;
    match engine {
        #[cfg(feature = "postgres")]
        Engine::Postgres => PgStore::connect_with(postgres_options(config)?, pool)
            .await
            .map(AnyStore::from)
            .map_err(text),
        #[cfg(feature = "mysql")]
        Engine::Mysql => MySqlStore::connect_with(mysql_options(config)?, pool)
            .await
            .map(AnyStore::from)
            .map_err(text),
        #[cfg(feature = "sqlite")]
        Engine::Sqlite => SqliteStore::open(sqlite_file(config)?, pool)
            .await
            .map(AnyStore::from)
            .map_err(text),
        #[cfg(feature = "redis")]
        Engine::Redis => key_value(AnyKv::Redis(redis_backend(config).await?), info).await,
        #[cfg(feature = "dynamodb")]
        Engine::Dynamodb => {
            let backend = dynamo_backend(fields_of(config)?).await?;
            key_value(AnyKv::Dynamo(Box::new(backend)), info).await
        }
        #[cfg(feature = "cassandra")]
        Engine::Cassandra => {
            let options = cassandra_options(fields_of(config)?)?;
            let backend = CassandraBackend::connect(&options)
                .await
                .map_err(|error| error.to_string())?;
            backend
                .adopt_layout()
                .await
                .map_err(|error| error.to_string())?;
            key_value(AnyKv::Cassandra(Box::new(backend)), info).await
        }
        Engine::Memory => key_value(AnyKv::Memory(MemoryBackend::default()), info).await,
        // Reached only in a build without some engine: `compiled` is asked first.
        #[allow(unreachable_patterns)]
        missing => Err(missing.not_compiled()),
    }
}

async fn within<T>(
    limit: Duration,
    attempt: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(limit, attempt)
        .await
        .unwrap_or_else(|_| {
            Err(format!(
                "the database did not answer in {} seconds",
                limit.as_secs()
            ))
        })
}

/// The error text without secrets, with the way out when TLS was required of an address.
fn explain(config: &DatabaseConfig, error: String) -> String {
    let mut text = without_secrets(config, error);
    if matches!(config, DatabaseConfig::Url(_)) && text.contains("TLS") {
        text = format!(
            "{text} (a database on another machine needs TLS with a trusted certificate; \
             a plain connection must be allowed with {OPT_OUT})"
        );
    }
    text
}

/// A database failure in a few words for the set-up page: never the text of the driver, which
/// may name an address or an account.
pub fn short_reason(error: &str) -> &'static str {
    let text = error.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&[
        "authentication",
        "access denied",
        "wrongpass",
        "noauth",
        "unrecognizedclient",
        "pg_hba",
    ]) {
        "authentication failed"
    } else if has(&["did not answer", "timed out", "timeout"]) {
        "timeout"
    } else if has(&[
        "tls",
        "ssl",
        "certificate",
        "plain connection",
        "plain http",
    ]) {
        "TLS refused"
    } else if has(&["folder of the sqlite file"]) {
        "the folder of the SQLite file does not exist"
    } else if has(&["unknown database", "3d000", "keyspace does not exist"])
        || (has(&["does not exist"]) && has(&["database"]))
    {
        "database does not exist"
    } else if has(&["permission", "may not create", "noperm"]) {
        "the account lacks a permission"
    } else if has(&[
        "refused",
        "unreachable",
        "cannot be reached",
        "failed to lookup",
        "resolve",
        "name or service not known",
        "no route",
        "i/o error",
        "io error",
        "error communicating",
    ]) {
        "host unreachable"
    } else {
        "other error (see the broker log)"
    }
}

/// What is said at start-up when the operator opted out of the TLS rule.
pub const UNENCRYPTED_WARNING: &str = "the database opt-out is set: the connection to the \
     database is not encrypted";

/// Whether the operator opted out of the TLS rule for a database that is reached over a
/// network.
fn opted_out(config: &DatabaseConfig) -> bool {
    let networked = !matches!(
        config.engine(),
        Some(Engine::Sqlite | Engine::Memory) | None
    );
    networked
        && match config {
            DatabaseConfig::Url(_) => false,
            DatabaseConfig::UnencryptedUrl(_) => true,
            DatabaseConfig::Fields(fields) => fields.allow_unencrypted,
        }
}

/// The engine of the configuration, when this build has it (REQ-178).
fn compiled_engine(config: &DatabaseConfig) -> Result<Engine, String> {
    let engine = config.engine().ok_or_else(invalid_url)?;
    if engine.compiled() {
        Ok(engine)
    } else {
        Err(engine.not_compiled())
    }
}

/// Connects to the database, creating it when it is missing, and prepares its schema.
pub async fn open(config: &DatabaseConfig, pool: PoolSettings) -> Result<AnyStore, String> {
    let engine = compiled_engine(config)?;
    // The drivers make this future large: kept on the heap, off the stack of the caller.
    let store = within(OPEN_TIMEOUT, Box::pin(open_engine(config, engine, pool)))
        .await
        .map_err(|error| explain(config, error))?;
    if opted_out(config) {
        tracing::warn!("{UNENCRYPTED_WARNING}");
    }
    Ok(store)
}

#[cfg(feature = "postgres")]
/// Whether the account may create the PostgreSQL database that does not exist yet.
async fn may_create(options: PgConnectOptions) -> Result<(), String> {
    let text = |error: sqlx::Error| error.to_string();
    let mut server = options.database("postgres").connect().await.map_err(text)?;
    let allowed: bool = sqlx::query_scalar(
        "SELECT rolcreatedb OR rolsuper FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&mut server)
    .await
    .map_err(text)?;
    server.close().await.map_err(text)?;
    if allowed {
        Ok(())
    } else {
        Err(super::postgres::NO_CREATE_RIGHT.to_owned())
    }
}

async fn try_engine(config: &DatabaseConfig, engine: Engine) -> Result<(), String> {
    #[cfg(any(feature = "postgres", feature = "mysql"))]
    let text = |error: sqlx::Error| error.to_string();
    // A build without any engine has nothing to look at.
    #[cfg(not(any(
        feature = "postgres",
        feature = "mysql",
        feature = "sqlite",
        feature = "redis",
        feature = "dynamodb",
        feature = "cassandra"
    )))]
    let _ = config;
    match engine {
        #[cfg(feature = "postgres")]
        Engine::Postgres => {
            let options = postgres_options(config)?;
            match options.connect().await {
                Ok(connection) => connection.close().await.map_err(text),
                Err(error) if super::postgres::is_missing_database(&error) => {
                    may_create(options).await
                }
                Err(error) => Err(error.to_string()),
            }
        }
        #[cfg(feature = "mysql")]
        Engine::Mysql => match mysql_options(config)?.connect().await {
            Ok(connection) => connection.close().await.map_err(text),
            // An unknown database is created when the settings are saved.
            Err(error) if error.to_string().contains("1049") => Ok(()),
            Err(error) => Err(error.to_string()),
        },
        #[cfg(feature = "sqlite")]
        Engine::Sqlite => {
            let file = sqlite_file(config)?;
            let folder = file.parent().filter(|f| !f.as_os_str().is_empty());
            if folder.is_some_and(|folder| !folder.is_dir()) {
                Err("the folder of the SQLite file does not exist".to_owned())
            } else {
                Ok(())
            }
        }
        #[cfg(feature = "redis")]
        Engine::Redis => redis_backend(config).await.map(drop),
        // These two can only be checked by preparing them, which changes nothing that exists.
        #[cfg(feature = "dynamodb")]
        Engine::Dynamodb => dynamo_backend(fields_of(config)?).await.map(drop),
        #[cfg(feature = "cassandra")]
        Engine::Cassandra => CassandraBackend::connect(&cassandra_options(fields_of(config)?)?)
            .await
            .map(drop)
            .map_err(|error| error.to_string()),
        Engine::Memory => Ok(()),
        #[allow(unreachable_patterns)]
        missing => Err(missing.not_compiled()),
    }
}

/// Checks that the database can be reached and, if it is missing, created.
pub async fn test(config: &DatabaseConfig) -> Result<(), String> {
    let engine = compiled_engine(config)?;
    within(TEST_TIMEOUT, try_engine(config, engine))
        .await
        .map_err(|error| explain(config, format!("cannot connect to the database: {error}")))
}

#[cfg(test)]
mod tests {
    use aws_sdk_dynamodb::config::{BehaviorVersion, Credentials, Region};
    use serde_json::json;

    use super::*;
    use crate::config::DatabaseUrl;

    fn address(url: &str) -> DatabaseConfig {
        DatabaseConfig::Url(DatabaseUrl(url.to_owned()))
    }

    fn allowed(url: &str) -> DatabaseConfig {
        DatabaseConfig::UnencryptedUrl(DatabaseUrl(url.to_owned()))
    }

    // covers: REQ-097
    #[test]
    fn a_driver_error_becomes_a_short_reason_without_its_text() {
        for (error, reason) in [
            (
                "password authentication failed for user \"u\"",
                "authentication failed",
            ),
            ("Access denied for user 'u'@'h'", "authentication failed"),
            ("Redis: authentication failed", "authentication failed"),
            ("the database did not answer in 5 seconds", "timeout"),
            (
                "error communicating with database: TLS handshake",
                "TLS refused",
            ),
            (
                "a Redis server on another machine needs TLS: use rediss://",
                "TLS refused",
            ),
            ("database \"b\" does not exist", "database does not exist"),
            ("1049 Unknown database 'b'", "database does not exist"),
            (
                "the folder of the SQLite file does not exist",
                "the folder of the SQLite file does not exist",
            ),
            (
                "error communicating with database: Connection refused",
                "host unreachable",
            ),
            ("failed to lookup address information", "host unreachable"),
            (
                super::super::postgres::NO_CREATE_RIGHT,
                "the account lacks a permission",
            ),
            (
                "postgres://u:secret@h/b is odd",
                "other error (see the broker log)",
            ),
        ] {
            assert_eq!(short_reason(error), reason, "{error}");
        }
    }

    // covers: REQ-085
    #[test]
    fn one_rule_decides_tls_for_every_engine() {
        use TlsRule::{LocalOnly, OptedOut, Required};
        assert_eq!(
            tls_rule(["127.0.0.1", "[::1]", "localhost"], false),
            LocalOnly
        );
        assert_eq!(tls_rule(["127.0.0.1", "db.example"], false), Required);
        assert_eq!(tls_rule(["db.example"], true), OptedOut);
        for (engine, extra) in [
            ("postgres", json!({"host": "db.example"})),
            ("mysql", json!({"host": "db.example"})),
            ("redis", json!({"host": "db.example"})),
            (
                "cassandra",
                json!({"contact_points": "127.0.0.1:9042,db.example:9042"}),
            ),
        ] {
            let mut fields = json!({"engine": engine, "name": "b", "user": "u"});
            for (key, value) in extra.as_object().unwrap() {
                fields[key] = value.clone();
            }
            let strict: DatabaseSettings = serde_json::from_value(fields.clone()).unwrap();
            assert_eq!(strict.tls_rule(), Required, "{engine}");
            fields["allow_unencrypted"] = true.into();
            let open: DatabaseSettings = serde_json::from_value(fields).unwrap();
            assert_eq!(open.tls_rule(), OptedOut, "{engine}");
        }
        // SQLite engines and DynamoDB: the request address is judged.
        assert!(is_remote_plain("http://db.example/"));
    }

    // covers: REQ-086
    #[test]
    fn the_opt_out_is_noticed_for_every_networked_database() {
        assert!(UNENCRYPTED_WARNING.contains("not encrypted"));
        for url in [
            "postgres://u:p@db.example/b",
            "mysql://u:p@db.example/b",
            "redis://cache.example",
        ] {
            assert!(opted_out(&allowed(url)), "{url}");
            assert!(!opted_out(&address(url)), "{url}");
        }
        assert!(!opted_out(&allowed("sqlite:///tmp/x.db")));
        for engine in ["postgres", "mysql", "redis", "cassandra", "dynamodb"] {
            let fields = json!({"engine": engine, "allow_unencrypted": true});
            let fields: DatabaseSettings = serde_json::from_value(fields).unwrap();
            assert!(
                opted_out(&DatabaseConfig::Fields(Box::new(fields))),
                "{engine}"
            );
        }
    }

    // covers: REQ-062, REQ-071
    #[test]
    fn an_address_of_another_machine_requires_verified_tls() {
        for url in [
            "postgres://u:p@db.example/b",
            "postgres://u:p@db.example/b?sslmode=disable",
            "postgres://u:p@localhost/b?host=db.example",
            "postgres://u:p@localhost/b?hostaddr=192.0.2.1&sslmode=prefer",
            "postgres://u:p@localhost/b?host%61ddr=192.0.2.1",
        ] {
            let options = postgres_options(&address(url)).unwrap();
            assert!(
                matches!(options.get_ssl_mode(), PgSslMode::VerifyFull),
                "{url}"
            );
        }
        let url = "mysql://u:p@db.example/b?ssl-mode=DISABLED";
        let options = mysql_options(&address(url)).unwrap();
        assert!(matches!(
            options.get_ssl_mode(),
            MySqlSslMode::VerifyIdentity
        ));
        // A trusted authority file in the URL is kept and the identity check stays on.
        let url = "mysql://u:p@mysql/b?ssl-ca=/run/tls/ca.crt";
        let options = mysql_options(&address(url)).unwrap();
        assert!(matches!(
            options.get_ssl_mode(),
            MySqlSslMode::VerifyIdentity
        ));
        assert!(options.to_url_lossy().as_str().contains("ssl-ca="));
        // The opt-out and the machine itself keep the URL as written.
        for config in [
            allowed("postgres://u:p@db.example/b?sslmode=disable"),
            address("postgres://u:p@127.0.0.1/b?sslmode=disable"),
            address("postgres://u:p@[::1]/b?sslmode=disable"),
            address("postgres://u:p@db.example/b?host=/run/pg&sslmode=disable"),
            address("postgres://u:p@db.example/b?hostaddr=127.0.0.1&sslmode=disable"),
        ] {
            let options = postgres_options(&config).unwrap();
            assert!(
                matches!(options.get_ssl_mode(), PgSslMode::Disable),
                "{config:?}"
            );
        }
        for config in [
            allowed("mysql://u:p@db.example/b?ssl-mode=DISABLED"),
            address("mysql://u:p@localhost/b?ssl-mode=DISABLED"),
            address("mysql://u:p@db.example/b?socket=/run/my.sock&ssl-mode=DISABLED"),
        ] {
            let options = mysql_options(&config).unwrap();
            assert!(
                matches!(options.get_ssl_mode(), MySqlSslMode::Disabled),
                "{config:?}"
            );
        }
    }

    // covers: REQ-071
    #[test]
    fn the_fields_of_another_machine_require_tls_unless_opted_out() {
        let fields = |host: &str, allow_unencrypted| {
            DatabaseConfig::Fields(Box::new(DatabaseSettings {
                host: host.into(),
                name: "b".into(),
                user: "u".into(),
                allow_unencrypted,
                ..DatabaseSettings::default()
            }))
        };
        for (host, allow, forced) in [
            ("db.example", false, true),
            ("db.example", true, false),
            ("127.0.0.1", false, false),
        ] {
            let config = fields(host, allow);
            let postgres = postgres_options(&config).unwrap().get_ssl_mode();
            let mysql = mysql_options(&config).unwrap().get_ssl_mode();
            assert_eq!(
                matches!(postgres, PgSslMode::VerifyFull),
                forced,
                "{host} {allow}"
            );
            assert_eq!(
                matches!(mysql, MySqlSslMode::VerifyIdentity),
                forced,
                "{host} {allow}"
            );
        }
    }

    // covers: REQ-062, REQ-071
    #[tokio::test]
    async fn a_plain_redis_address_of_another_machine_is_refused() {
        for url in [
            "redis://u:secret-pw@cache.example",
            "rediss://cache.example/#insecure",
        ] {
            let refused = open(&address(url), PoolSettings::default())
                .await
                .map(drop)
                .unwrap_err();
            assert!(refused.contains("another machine"), "{refused}");
            assert!(!refused.contains("secret-pw"));
            assert!(test(&address(url)).await.is_err());
        }
        for url in [
            "redis://127.0.0.1",
            "redis://localhost:6380",
            "rediss://cache.example",
        ] {
            assert_eq!(check_redis_url(url), Ok(()), "{url}");
        }
        assert!(check_redis_url("redis://:x").is_err());
        // The opt-out lets the plain address through to the connection itself.
        let tried = test(&allowed("redis://cache.invalid")).await.unwrap_err();
        assert!(!tried.contains("another machine"), "{tried}");
        let hint = explain(&address("postgres://h/b"), "no TLS".to_owned());
        assert!(hint.contains("--database-allow-unencrypted"), "{hint}");
        assert_eq!(
            explain(&allowed("postgres://h/b"), "no TLS".into()),
            "no TLS"
        );
    }

    // covers: REQ-174
    #[tokio::test]
    async fn a_plain_remote_dynamodb_endpoint_is_refused_at_set_up_and_at_start_up() {
        let fields = |endpoint: &str, allow_unencrypted| DatabaseSettings {
            engine: Engine::Dynamodb,
            region: "eu-west-1".into(),
            name: "b".into(),
            endpoint: endpoint.into(),
            allow_unencrypted,
            ..DatabaseSettings::default()
        };
        // Set-up: what `config database set` and the set-up page check.
        for refused in [
            "http://db.invalid:8000",
            "http://127.0.0.1@db.invalid",
            "ftp://127.0.0.1",
        ] {
            assert!(fields(refused, false).validate().is_err(), "{refused}");
        }
        for (endpoint, opted_out) in [
            ("http://db.invalid:8000", true),
            ("http://127.0.0.1:8000", false),
            ("http://localhost:8000", false),
            ("http://[::1]:8000", false),
            ("https://db.invalid", false),
        ] {
            fields(endpoint, opted_out).validate().unwrap();
        }
        // Start-up: a settings file edited by hand never passed that check.
        let edited = fields("http://db.invalid:8000", false);
        let config = DatabaseConfig::Fields(Box::new(edited));
        let error = open(&config, PoolSettings::default()).await.unwrap_err();
        assert!(error.to_string().contains("use https://"), "{error}");
    }

    // covers: REQ-062, REQ-071
    #[tokio::test]
    async fn dynamodb_sends_nothing_in_clear_to_another_machine() {
        assert!(is_remote_plain("http://db.example:8000/"));
        for safe in [
            "https://db.example/",
            "http://127.0.0.1:8000/",
            "http://[::1]:8000/",
        ] {
            assert!(!is_remote_plain(safe), "{safe}");
        }
        // As when the AWS environment or profile names the endpoint.
        let config = aws_sdk_dynamodb::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new("eu-west-1"))
            .endpoint_url("http://db.invalid:8000")
            .credentials_provider(Credentials::new("test", "test", None, None, "test"))
            .build();
        let error = DynamoBackend::connect(encrypted_only(config), "b")
            .await
            .unwrap_err();
        assert!(error.to_string().contains("DynamoDB"), "{error}");
    }
}
