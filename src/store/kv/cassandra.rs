// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Cassandra: one table `kv` in the keyspace. Conditional writes are lightweight transactions,
//! which are atomic within one partition only: every record that takes part in a transaction
//! (`meta`, `services`, `faults`, `audit`, `pairs`, `events/*`,
//! `runs/*`) is in the one partition `core`, with its
//! collection at the start of its key. The other collections (documents, archive, publication
//! log) have a partition each. Only prepared or constant statements are used.

use std::{sync::Arc, time::Duration};

use futures_util::TryStreamExt;
use rustls::{ClientConfig, RootCertStore};
use scylla::{
    client::{
        execution_profile::ExecutionProfile, session::Session, session_builder::SessionBuilder,
    },
    cluster::{NodeAddr, metadata::Peer},
    policies::host_filter::HostFilter,
    statement::{
        Consistency, SerialConsistency,
        batch::{Batch, BatchType},
        prepared::PreparedStatement,
    },
    value::{CqlValue, Row},
};

use super::{Action, Item, KvBackend, Op, PAGE};
use crate::{
    model::DatabaseName,
    settings::TlsRule,
    store::{Result, StoreError},
};

/// The partition of the records that change together.
const CORE: &str = "core";
/// Between the collection and the key inside [`CORE`]; no name holds a control character.
const SEPARATOR: char = '\u{1}';

fn is_core(collection: &str) -> bool {
    matches!(
        collection,
        "meta" | "services" | "faults" | "audit" | "pairs"
    ) || collection.starts_with("events/")
        || collection.starts_with("runs/")
}

/// The partition and clustering key of a record.
fn place(collection: &str, key: &str) -> (String, String) {
    if is_core(collection) {
        (CORE.to_owned(), format!("{collection}{SEPARATOR}{key}"))
    } else {
        (collection.to_owned(), key.to_owned())
    }
}

/// How to reach a Cassandra cluster. It has no `Debug`: it holds a password.
pub struct CassandraOptions {
    /// `host:port` of one or more nodes.
    pub nodes: Vec<String>,
    /// User and password, when the cluster asks for them.
    pub login: Option<(String, String)>,
    /// What the TLS rule of the contact points asks of every node.
    pub tls: TlsRule,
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
    /// One lightweight transaction of this broker at a time. Nearly all of them are on the
    /// partition `core`, where Paxos rounds that compete end in write timeouts, with an outcome
    /// nobody knows, as soon as the node is loaded. Other instances still compete.
    turn: Arc<tokio::sync::Mutex<()>>,
    get: PreparedStatement,
    put: PreparedStatement,
    create: PreparedStatement,
    replace: PreparedStatement,
    delete: PreparedStatement,
    list: PreparedStatement,
    list_core: PreparedStatement,
    keys: PreparedStatement,
    check: PreparedStatement,
    delete_at: PreparedStatement,
    delete_existing: PreparedStatement,
    table: String,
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
    let provider = Arc::new(crate::transport::crypto_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failure)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Whether a node may be used over a plain connection that must stay on this machine. A
/// contact point is not translatable: it was checked by the TLS rule itself.
fn stays_local(address: &NodeAddr) -> bool {
    match address {
        NodeAddr::Untranslatable(_) => true,
        other => other.ip().to_canonical().is_loopback(),
    }
}

/// Refuses the discovered nodes on other machines.
struct LocalNodes;

impl HostFilter for LocalNodes {
    fn accept(&self, peer: &Peer) -> bool {
        let local = stays_local(&peer.address);
        if !local {
            tracing::warn!(
                "a Cassandra node on another machine is not used: the connection to it would \
                 not be encrypted"
            );
        }
        local
    }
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
        // The driver connects to every node it discovers. With TLS they all use the one
        // context of the session; without it and without the opt-out, only nodes on this
        // machine may be used (REQ-085).
        match options.tls {
            TlsRule::Required => builder = builder.tls_context(Some(tls_config()?)),
            TlsRule::LocalOnly => builder = builder.host_filter(Arc::new(LocalNodes)),
            TlsRule::OptedOut => {}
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
        let mut list = prepare(format!("SELECT key, value FROM {table} WHERE coll = ?")).await?;
        let mut list_core = prepare(format!(
            "SELECT key, value FROM {table} WHERE coll = ? AND key >= ? AND key < ?"
        ))
        .await?;
        let mut keys = prepare(format!("SELECT key FROM {table} WHERE coll = ?")).await?;
        // Whole collections arrive one page at a time.
        for statement in [&mut list, &mut list_core, &mut keys] {
            statement.set_page_size(PAGE.into());
        }
        // Sets the version it requires: a condition that changes nothing.
        let check = prepare(format!(
            "UPDATE {table} SET version = ? WHERE coll = ? AND key = ? IF version = ?"
        ))
        .await?;
        let delete_at = prepare(format!(
            "DELETE FROM {table} WHERE coll = ? AND key = ? IF version = ?"
        ))
        .await?;
        let delete_existing = prepare(format!(
            "DELETE FROM {table} WHERE coll = ? AND key = ? IF EXISTS"
        ))
        .await?;
        Ok(Self {
            session: Arc::new(session),
            turn: Arc::default(),
            get,
            put,
            create,
            replace,
            delete,
            list,
            list_core,
            keys,
            check,
            delete_at,
            delete_existing,
            table,
        })
    }

    /// Releases before 0.4.0 gave every collection its own partition: the records that now
    /// change together are moved to [`CORE`], keeping their versions. Safe to run again.
    /// Called when the broker opens the database, not by a test of the connection.
    pub async fn adopt_layout(&self) -> Result<()> {
        let table = &self.table;
        let partitions: Vec<(String,)> = self
            .session
            .query_iter(format!("SELECT DISTINCT coll FROM {table}"), ())
            .await
            .map_err(failure)?
            .rows_stream::<(String,)>()
            .map_err(failure)?
            .map_err(failure)
            .try_collect()
            .await?;
        for (collection,) in partitions {
            if !is_core(&collection) {
                continue;
            }
            let rows: Vec<(String, Vec<u8>, i64)> = self
                .session
                .query_iter(
                    format!("SELECT key, value, version FROM {table} WHERE coll = ?"),
                    (&collection,),
                )
                .await
                .map_err(failure)?
                .rows_stream::<(String, Vec<u8>, i64)>()
                .map_err(failure)?
                .map_err(failure)
                .try_collect()
                .await?;
            for (key, value, version) in rows {
                let (partition, key) = place(&collection, &key);
                self.session
                    .query_unpaged(
                        format!(
                            "INSERT INTO {table} (coll, key, value, version) \
                             VALUES (?, ?, ?, ?) IF NOT EXISTS"
                        ),
                        (partition, key, value, version),
                    )
                    .await
                    .map_err(failure)?;
            }
            self.session
                .query_unpaged(
                    format!("DELETE FROM {table} WHERE coll = ?"),
                    (&collection,),
                )
                .await
                .map_err(failure)?;
        }
        Ok(())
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
        let _turn = self.turn.lock().await;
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
            .execute_unpaged(&self.get, place(collection, key))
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
        let (partition, key) = place(collection, key);
        self.session
            .execute_unpaged(&self.put, (partition, key, value))
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        let (partition, key) = place(collection, key);
        self.conditional(&self.create, (partition, key, value))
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
        let (partition, key) = place(collection, key);
        self.conditional(
            &self.replace,
            (value, expected + 1, partition, key, expected),
        )
        .await
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        // A plain delete of a record written by lightweight transactions may be ordered
        // before them: inside `core` it is one too.
        let (statement, _turn) = if is_core(collection) {
            (&self.delete_existing, Some(self.turn.lock().await))
        } else {
            (&self.delete, None)
        };
        self.session
            .execute_unpaged(statement, place(collection, key))
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let prefix = format!("{collection}{SEPARATOR}");
        let pager = if is_core(collection) {
            let end = format!("{collection}\u{2}");
            self.session
                .execute_iter(self.list_core.clone(), (CORE, &prefix, end))
                .await
        } else {
            self.session
                .execute_iter(self.list.clone(), (collection,))
                .await
        };
        let mut found: Vec<(String, Vec<u8>)> = pager
            .map_err(failure)?
            .rows_stream::<(String, Vec<u8>)>()
            .map_err(failure)?
            .map_err(failure)
            .try_collect()
            .await?;
        if is_core(collection) {
            for (key, _) in &mut found {
                key.drain(..prefix.len().min(key.len()));
            }
        }
        Ok(found)
    }

    /// Used for the collections that have a partition each.
    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        if is_core(collection) {
            return Ok(self
                .list(collection)
                .await?
                .into_iter()
                .map(|(k, _)| k)
                .collect());
        }
        let rows: Vec<(String,)> = self
            .session
            .execute_iter(self.keys.clone(), (collection,))
            .await
            .map_err(failure)?
            .rows_stream::<(String,)>()
            .map_err(failure)?
            .map_err(failure)
            .try_collect()
            .await?;
        Ok(rows.into_iter().map(|(key,)| key).collect())
    }

    /// One conditional batch on the partition `core`.
    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        let version = |at: u64| i64::try_from(at).map(CqlValue::BigInt).map_err(failure);
        let mut batch = Batch::new(BatchType::Logged);
        let mut values: Vec<Vec<Option<CqlValue>>> = Vec::new();
        for op in ops {
            if !is_core(&op.collection) {
                return Err(failure("a transaction outside its partition"));
            }
            let (partition, key) = place(&op.collection, &op.key);
            let at_key = [CqlValue::Text(partition), CqlValue::Text(key)].map(Some);
            let (statement, row) = match op.action {
                Action::Check(at) => {
                    let mut row = vec![Some(version(at)?)];
                    row.extend(at_key);
                    row.push(Some(version(at)?));
                    (&self.check, row)
                }
                Action::Create(value) => {
                    let mut row = at_key.to_vec();
                    row.push(Some(CqlValue::Blob(value)));
                    (&self.create, row)
                }
                Action::Replace(at, value) => {
                    let mut row = vec![Some(CqlValue::Blob(value)), Some(version(at + 1)?)];
                    row.extend(at_key);
                    row.push(Some(version(at)?));
                    (&self.replace, row)
                }
                Action::Put(value) => {
                    let mut row = at_key.to_vec();
                    row.push(Some(CqlValue::Blob(value)));
                    (&self.put, row)
                }
                Action::Delete => (&self.delete, at_key.to_vec()),
                Action::DeleteAt(at) => {
                    let mut row = at_key.to_vec();
                    row.push(Some(version(at)?));
                    (&self.delete_at, row)
                }
            };
            batch.append_statement(statement.clone());
            values.push(row);
        }
        let _turn = self.turn.lock().await;
        let rows = self
            .session
            .batch(&batch, values)
            .await
            .map_err(failure)?
            .into_rows_result();
        // A batch without any condition returns no rows.
        let Ok(rows) = rows else { return Ok(true) };
        let row: Option<Row> = rows
            .rows::<Row>()
            .map_err(failure)?
            .next()
            .transpose()
            .map_err(failure)?;
        Ok(row.is_none_or(|row| {
            row.columns
                .first()
                .and_then(Option::as_ref)
                .and_then(CqlValue::as_boolean)
                .unwrap_or(false)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-085
    #[test]
    fn a_plain_cluster_uses_no_discovered_node_on_another_machine() {
        let at = |text: &str| text.parse().unwrap();
        assert!(stays_local(&NodeAddr::Translatable(at("127.0.0.1:9042"))));
        assert!(stays_local(&NodeAddr::Translatable(at("[::1]:9042"))));
        assert!(!stays_local(&NodeAddr::Translatable(at("192.0.2.5:9042"))));
        assert!(stays_local(&NodeAddr::Untranslatable(at("127.0.0.1:9042"))));
    }
}
