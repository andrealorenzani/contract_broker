// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Cassandra: one table `kv` in the keyspace, partitioned by collection. Conditional writes are
//! lightweight transactions. Only prepared or constant statements are used.

use std::{sync::Arc, time::Duration};

use futures_util::TryStreamExt;
use rustls::{ClientConfig, RootCertStore};
use scylla::{
    client::{
        execution_profile::ExecutionProfile, session::Session, session_builder::SessionBuilder,
    },
    statement::{Consistency, SerialConsistency, prepared::PreparedStatement},
    value::Row,
};

use super::{Item, KvBackend};
use crate::{
    model::DatabaseName,
    store::{Result, StoreError},
};

/// How to reach a Cassandra cluster. It has no `Debug`: it holds a password.
pub struct CassandraOptions {
    /// `host:port` of one or more nodes.
    pub nodes: Vec<String>,
    /// User and password, when the cluster asks for them.
    pub login: Option<(String, String)>,
    /// Use TLS with certificate verification.
    pub tls: bool,
    /// Keyspace.
    pub keyspace: DatabaseName,
    /// Replicas of a keyspace the broker creates.
    pub replication_factor: u32,
    /// Data centre of the replicas; without one the simple strategy is used. Letters,
    /// digits, '_' and '-' only, which is checked again before it is written into a statement.
    pub data_center: Option<String>,
}

/// Records in a Cassandra keyspace.
#[derive(Debug, Clone)]
pub struct CassandraBackend {
    session: Arc<Session>,
    get: PreparedStatement,
    put: PreparedStatement,
    create: PreparedStatement,
    replace: PreparedStatement,
    delete: PreparedStatement,
    list: PreparedStatement,
}

fn failure(error: impl std::fmt::Display) -> StoreError {
    // Statements carry their values apart, so the text of an error holds no secret.
    StoreError::Backend(format!("Cassandra: {error}"))
}

fn tls_config() -> Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    for certificate in rustls_native_certs::load_native_certs().certs {
        // A certificate that cannot be read is simply not trusted.
        let _ = roots.add(certificate);
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failure)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

impl CassandraBackend {
    /// Connects, creates the keyspace and the table when they are missing.
    pub async fn connect(options: &CassandraOptions) -> Result<Self> {
        let profile = ExecutionProfile::builder()
            .consistency(Consistency::LocalQuorum)
            .serial_consistency(Some(SerialConsistency::LocalSerial))
            .request_timeout(Some(Duration::from_secs(30)))
            .build();
        let mut builder = SessionBuilder::new()
            .known_nodes(&options.nodes)
            .connection_timeout(Duration::from_secs(5))
            .default_execution_profile_handle(profile.into_handle());
        if let Some((user, password)) = &options.login {
            builder = builder.user(user, password);
        }
        if options.tls {
            builder = builder.tls_context(Some(tls_config()?));
        }
        let session = builder.build().await.map_err(failure)?;
        Self::ensure(&session, options).await?;
        let keyspace = options.keyspace.as_str();
        // `DatabaseName` allows only characters that need no escaping inside the quotes.
        let table = format!("\"{keyspace}\".kv");
        let prepare = async |statement: String| session.prepare(statement).await.map_err(failure);
        let get = prepare(format!(
            "SELECT value, version FROM {table} WHERE coll = ? AND key = ?"
        ))
        .await?;
        let put = prepare(format!(
            "INSERT INTO {table} (coll, key, value, version) VALUES (?, ?, ?, 1)"
        ))
        .await?;
        let create = prepare(format!(
            "INSERT INTO {table} (coll, key, value, version) VALUES (?, ?, ?, 1) IF NOT EXISTS"
        ))
        .await?;
        let replace = prepare(format!(
            "UPDATE {table} SET value = ?, version = ? WHERE coll = ? AND key = ? IF version = ?"
        ))
        .await?;
        let delete = prepare(format!("DELETE FROM {table} WHERE coll = ? AND key = ?")).await?;
        let list = prepare(format!("SELECT key, value FROM {table} WHERE coll = ?")).await?;
        Ok(Self {
            session: Arc::new(session),
            get,
            put,
            create,
            replace,
            delete,
            list,
        })
    }

    async fn ensure(session: &Session, options: &CassandraOptions) -> Result<()> {
        let keyspace = options.keyspace.as_str();
        let found = session
            .query_unpaged(
                "SELECT table_name FROM system_schema.tables
                  WHERE keyspace_name = ? AND table_name = 'kv'",
                (keyspace,),
            )
            .await
            .map_err(failure)?
            .into_rows_result()
            .map_err(failure)?;
        if found.rows_num() > 0 {
            return Ok(());
        }
        let factor = options.replication_factor;
        let safe = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
        if options
            .data_center
            .as_ref()
            .is_some_and(|centre| !centre.bytes().all(safe))
        {
            return Err(failure("invalid data centre name"));
        }
        let replication = options.data_center.as_ref().map_or_else(
            || format!("'class': 'SimpleStrategy', 'replication_factor': {factor}"),
            |centre| format!("'class': 'NetworkTopologyStrategy', '{centre}': {factor}"),
        );
        let refused = |error: scylla::errors::ExecutionError| {
            let text = error.to_string();
            if text.to_ascii_lowercase().contains("unauthorized")
                || text.contains("has no CREATE permission")
            {
                StoreError::Backend(
                    "the account may not create the keyspace: it needs the CREATE permission"
                        .into(),
                )
            } else {
                failure(text)
            }
        };
        for statement in [
            format!(
                "CREATE KEYSPACE IF NOT EXISTS \"{keyspace}\" WITH replication = {{{replication}}}"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS \"{keyspace}\".kv (coll text, key text, value blob, \
                 version bigint, PRIMARY KEY ((coll), key))"
            ),
        ] {
            session
                .query_unpaged(statement, ())
                .await
                .map_err(refused)?;
        }
        session.await_schema_agreement().await.map_err(failure)?;
        Ok(())
    }

    /// Runs a conditional write: the first column of the answer says whether it was applied.
    async fn conditional(
        &self,
        statement: &PreparedStatement,
        values: impl scylla::serialize::row::SerializeRow,
    ) -> Result<bool> {
        let rows = self
            .session
            .execute_unpaged(statement, values)
            .await
            .map_err(failure)?
            .into_rows_result()
            .map_err(failure)?;
        let row: Row = rows.single_row().map_err(failure)?;
        Ok(row
            .columns
            .first()
            .and_then(Option::as_ref)
            .and_then(scylla::value::CqlValue::as_boolean)
            .unwrap_or(false))
    }
}

impl KvBackend for CassandraBackend {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        let rows = self
            .session
            .execute_unpaged(&self.get, (collection, key))
            .await
            .map_err(failure)?
            .into_rows_result()
            .map_err(failure)?;
        let row: Option<(Vec<u8>, i64)> = rows.maybe_first_row().map_err(failure)?;
        Ok(row.map(|(value, version)| Item {
            value,
            version: version.unsigned_abs(),
        }))
    }

    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        self.session
            .execute_unpaged(&self.put, (collection, key, value))
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        self.conditional(&self.create, (collection, key, value))
            .await
    }

    async fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> Result<bool> {
        let expected = i64::try_from(expected).map_err(failure)?;
        self.conditional(
            &self.replace,
            (value, expected + 1, collection, key, expected),
        )
        .await
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        self.session
            .execute_unpaged(&self.delete, (collection, key))
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        self.session
            .execute_iter(self.list.clone(), (collection,))
            .await
            .map_err(failure)?
            .rows_stream::<(String, Vec<u8>)>()
            .map_err(failure)?
            .map_err(failure)
            .try_collect()
            .await
    }
}
