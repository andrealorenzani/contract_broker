// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The key-value engines: one implementation of the store traits over the few operations of
//! [`KvBackend`].
//!
//! Every write that depends on another record (the token, the owner) is one
//! [`KvBackend::transact`]: the records it was decided on are unchanged and everything is
//! written, or nothing is.
//!
//! Layout (collection / key):
//! - `meta/teams`, `meta/accounts`, `meta/names`, `meta/run_seq`: aggregates that are changed
//!   by one compare-and-set, so their rules (one active token per team, the last
//!   administrator, unique names and aliases) hold without transactions;
//! - `services/<name>`: versions, deployments and external files of one service. Documents are
//!   written first under a new identifier; the compare-and-set of this record makes them
//!   visible;
//! - `blobs/<id>#<n>`: documents, and records too large for one item, in chunks;
//! - `faults/<service>`, `events/<service>`, `runs/<service>`, `publications/<service>`;
//! - `pairs/<provider>`: the latest run of each consumer of a provider;
//! - `meta/retention`: the retention settings.

#[cfg(feature = "cassandra")]
pub mod cassandra;
#[cfg(feature = "dynamodb")]
pub mod dynamodb;
pub mod memory;
#[cfg(feature = "redis")]
pub mod redis;
mod retention;
mod security;
mod store;

use std::{
    future::Future,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{DatabaseInfo, Result, StoreError};
#[cfg(feature = "cassandra")]
pub use cassandra::{CassandraBackend, CassandraOptions};
#[cfg(feature = "dynamodb")]
pub use dynamodb::DynamoBackend;
pub use memory::MemoryBackend;
#[cfg(feature = "redis")]
pub use redis::RedisBackend;

/// Largest value of one item (DynamoDB refuses items over 400 KB).
const CHUNK: usize = 300_000;
/// Attempts of a compare-and-set before giving up.
const ATTEMPTS: u32 = 500;
/// Items an engine asks of its database at a time.
#[cfg(any(feature = "cassandra", feature = "dynamodb"))]
const PAGE: u16 = 500;
/// Collection of the chunks.
const BLOBS: &str = "blobs";

/// A stored record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Content.
    pub value: Vec<u8>,
    /// Changes with every replacement.
    pub version: u64,
}

/// One step of a [`KvBackend::transact`]. An item appears in one step only.
#[derive(Debug, Clone)]
pub struct Op {
    /// Collection of the item.
    pub collection: String,
    /// Key of the item.
    pub key: String,
    /// What must hold and what is done.
    pub action: Action,
}

/// What a step does; a version is a condition on the whole transaction.
#[derive(Debug, Clone)]
pub enum Action {
    /// The item still has this version; it is not changed.
    Check(u64),
    /// There is no item; it is written.
    Create(Vec<u8>),
    /// The item still has this version; it is replaced.
    Replace(u64, Vec<u8>),
    /// Writes the item whatever is there.
    Put(Vec<u8>),
    /// Removes the item, if there.
    Delete,
    /// The item still has this version; it is removed.
    DeleteAt(u64),
}

impl Op {
    /// A step on one item.
    pub fn new(collection: &str, key: &str, action: Action) -> Self {
        Self {
            collection: collection.to_owned(),
            key: key.to_owned(),
            action,
        }
    }
}

/// What an engine must offer.
pub trait KvBackend: Send + Sync + 'static {
    /// The item, read consistently.
    fn get(&self, collection: &str, key: &str)
    -> impl Future<Output = Result<Option<Item>>> + Send;

    /// Writes an item that nobody changes concurrently.
    fn put(
        &self,
        collection: &str,
        key: &str,
        value: Vec<u8>,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Writes an item only if there is none; false otherwise.
    fn create(
        &self,
        collection: &str,
        key: &str,
        value: Vec<u8>,
    ) -> impl Future<Output = Result<bool>> + Send;

    /// Replaces an item only if it still has the version `expected`; false otherwise.
    fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> impl Future<Output = Result<bool>> + Send;

    /// Removes an item, if there.
    fn delete(&self, collection: &str, key: &str) -> impl Future<Output = Result<()>> + Send;

    /// Every item of a collection.
    fn list(&self, collection: &str)
    -> impl Future<Output = Result<Vec<(String, Vec<u8>)>>> + Send;

    /// The keys of a collection, without reading the values where the engine allows.
    fn keys(&self, collection: &str) -> impl Future<Output = Result<Vec<String>>> + Send;

    /// Applies every step atomically, or none; false when a condition does not hold or
    /// another transaction is in the way. At most 100 steps.
    fn transact(&self, ops: Vec<Op>) -> impl Future<Output = Result<bool>> + Send;
}

/// The backend of one of the key-value engines.
#[derive(Debug)]
pub enum AnyKv {
    /// In memory.
    Memory(MemoryBackend),
    /// Redis.
    #[cfg(feature = "redis")]
    Redis(RedisBackend),
    /// DynamoDB.
    #[cfg(feature = "dynamodb")]
    Dynamo(Box<DynamoBackend>),
    /// Cassandra.
    #[cfg(feature = "cassandra")]
    Cassandra(Box<CassandraBackend>),
}

macro_rules! each {
    ($self:ident, $backend:ident => $call:expr) => {
        match $self {
            AnyKv::Memory($backend) => $call,
            #[cfg(feature = "redis")]
            AnyKv::Redis($backend) => $call,
            #[cfg(feature = "dynamodb")]
            AnyKv::Dynamo($backend) => $call,
            #[cfg(feature = "cassandra")]
            AnyKv::Cassandra($backend) => $call,
        }
    };
}

impl KvBackend for AnyKv {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        each!(self, backend => backend.get(collection, key).await)
    }

    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        each!(self, backend => backend.put(collection, key, value).await)
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        each!(self, backend => backend.create(collection, key, value).await)
    }

    async fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> Result<bool> {
        each!(self, backend => backend.replace(collection, key, expected, value).await)
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        each!(self, backend => backend.delete(collection, key).await)
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        each!(self, backend => backend.list(collection).await)
    }

    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        each!(self, backend => backend.keys(collection).await)
    }

    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        each!(self, backend => backend.transact(ops).await)
    }
}

/// Chunks of one value.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Blob {
    id: String,
    chunks: usize,
}

fn corrupt(error: serde_json::Error) -> StoreError {
    StoreError::Backend(format!("unreadable record: {error}"))
}

fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(corrupt)
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(corrupt)
}

/// A record as it was read.
struct Latest<T> {
    value: T,
    collection: &'static str,
    key: String,
    /// `None`: there is no record yet.
    version: Option<u64>,
    blob: Option<Blob>,
}

impl<T> Latest<T> {
    /// The condition that the record is still as read. A record that does not exist cannot
    /// be required to stay so without being written: no caller relies on one.
    fn unchanged(&self) -> Option<Op> {
        self.version
            .map(|version| Op::new(self.collection, &self.key, Action::Check(version)))
    }
}

/// The steps of one transaction with the chunks they bring and make unused.
#[derive(Default)]
struct Changes {
    ops: Vec<Op>,
    written: Vec<Blob>,
    replaced: Vec<Blob>,
}

/// The store of a key-value engine.
#[derive(Debug)]
pub struct KvStore<B> {
    backend: B,
    info: DatabaseInfo,
    /// Compare-and-set attempts that lost to another writer and were made again.
    retries: AtomicU64,
}

impl<B: KvBackend> KvStore<B> {
    /// A store over a connected backend. Writes the schema marker of a new database.
    pub async fn new(backend: B, info: DatabaseInfo) -> Result<Self> {
        backend.create("meta", "schema", b"1".to_vec()).await?;
        let store = Self {
            backend,
            info,
            retries: AtomicU64::new(0),
        };
        store.adopt_grants().await?;
        store.backfill_pairs().await?;
        // Finishes what a stop in the middle of a removal left.
        store.sweep().await?;
        Ok(store)
    }

    /// How many writes of this store were made again because another writer came first. A
    /// measurement of contention (REQ-115); it is neither served nor logged.
    pub fn retries(&self) -> u64 {
        self.retries.load(Ordering::Relaxed)
    }

    async fn write_blob(&self, bytes: &[u8]) -> Result<Blob> {
        let id = uuid::Uuid::now_v7().to_string();
        let mut chunks = 0;
        for chunk in bytes.chunks(CHUNK) {
            self.backend
                .put(BLOBS, &format!("{id}#{chunks}"), chunk.to_vec())
                .await?;
            chunks += 1;
        }
        Ok(Blob { id, chunks })
    }

    /// `None` when a chunk is gone: the value was replaced meanwhile.
    async fn read_blob(&self, blob: &Blob) -> Result<Option<Vec<u8>>> {
        let mut bytes = Vec::new();
        for n in 0..blob.chunks {
            let Some(item) = self.backend.get(BLOBS, &format!("{}#{n}", blob.id)).await? else {
                return Ok(None);
            };
            bytes.extend_from_slice(&item.value);
        }
        Ok(Some(bytes))
    }

    async fn delete_blob(&self, blob: &Blob) -> Result<()> {
        for n in 0..blob.chunks {
            self.backend
                .delete(BLOBS, &format!("{}#{n}", blob.id))
                .await?;
        }
        Ok(())
    }

    /// A record is `i` and its JSON, or `b` and the chunks that hold it.
    async fn pack<T: Serialize>(&self, value: &T) -> Result<(Vec<u8>, Option<Blob>)> {
        let bytes = encode(value)?;
        if bytes.len() < CHUNK {
            let mut record = vec![b'i'];
            record.extend(bytes);
            return Ok((record, None));
        }
        let blob = self.write_blob(&bytes).await?;
        let mut record = vec![b'b'];
        record.extend(encode(&blob)?);
        Ok((record, Some(blob)))
    }

    fn blob_of(record: &[u8]) -> Result<Option<Blob>> {
        match record.split_first() {
            Some((b'b', rest)) => Ok(Some(decode(rest)?)),
            _ => Ok(None),
        }
    }

    async fn unpack<T: DeserializeOwned>(&self, record: &[u8]) -> Result<Option<T>> {
        if let Some(blob) = Self::blob_of(record)? {
            return match self.read_blob(&blob).await? {
                Some(bytes) => Ok(Some(decode(&bytes)?)),
                None => Ok(None),
            };
        }
        Ok(Some(decode(record.get(1..).unwrap_or_default())?))
    }

    /// A record and its version.
    async fn load<T: DeserializeOwned>(
        &self,
        collection: &str,
        key: &str,
    ) -> Result<Option<(T, u64, Option<Blob>)>> {
        for _ in 0..ATTEMPTS {
            let Some(item) = self.backend.get(collection, key).await? else {
                return Ok(None);
            };
            if let Some(value) = self.unpack(&item.value).await? {
                return Ok(Some((value, item.version, Self::blob_of(&item.value)?)));
            }
        }
        Err(StoreError::Backend(format!(
            "the record {collection}/{key} is incomplete"
        )))
    }

    async fn read<T: DeserializeOwned + Default>(&self, collection: &str, key: &str) -> Result<T> {
        Ok(self
            .load(collection, key)
            .await?
            .map(|(value, ..)| value)
            .unwrap_or_default())
    }

    /// Writes a record that nobody changes concurrently.
    async fn write<T: Serialize>(&self, collection: &str, key: &str, value: &T) -> Result<()> {
        let (record, _) = self.pack(value).await?;
        self.backend.put(collection, key, record).await
    }

    /// A record to be changed in a transaction; the default one when there is none.
    async fn latest<T: DeserializeOwned + Default>(
        &self,
        collection: &'static str,
        key: &str,
    ) -> Result<Latest<T>> {
        let (value, version, blob) = match self.load::<T>(collection, key).await? {
            Some((value, version, blob)) => (value, Some(version), blob),
            None => (T::default(), None, None),
        };
        Ok(Latest {
            value,
            collection,
            key: key.to_owned(),
            version,
            blob,
        })
    }

    /// Adds to `changes` the replacement of a record, if it is still as it was read.
    async fn replacing<T: Serialize>(
        &self,
        changes: &mut Changes,
        record: &Latest<T>,
    ) -> Result<()> {
        let (value, new) = self.pack(&record.value).await?;
        let action = match record.version {
            Some(version) => Action::Replace(version, value),
            None => Action::Create(value),
        };
        changes
            .ops
            .push(Op::new(record.collection, &record.key, action));
        changes.written.extend(new);
        changes.replaced.extend(record.blob.clone());
        Ok(())
    }

    /// Applies the changes at once, and removes the chunks that are then unused.
    async fn apply(&self, changes: Changes) -> Result<bool> {
        // On an error the outcome may be unknown: the chunks are kept.
        let applied = self.backend.transact(changes.ops).await?;
        let unused = if applied {
            changes.replaced
        } else {
            changes.written
        };
        for blob in unused {
            self.delete_blob(&blob).await?;
        }
        Ok(applied)
    }

    /// Changes a record by compare-and-set, retrying while others change it too. `change`
    /// returns whether it changed the record; its error writes nothing.
    async fn update<T, R>(
        &self,
        collection: &str,
        key: &str,
        mut change: impl FnMut(&mut T) -> Result<(bool, R)> + Send,
    ) -> Result<R>
    where
        T: Serialize + DeserializeOwned + Default + Send,
        R: Send,
    {
        for attempt in 0..ATTEMPTS {
            let (mut value, version, old) = match self.load::<T>(collection, key).await? {
                Some((value, version, blob)) => (value, Some(version), blob),
                None => (T::default(), None, None),
            };
            let (changed, result) = change(&mut value)?;
            if !changed {
                return Ok(result);
            }
            if self.commit(collection, key, version, old, &value).await? {
                return Ok(result);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    /// Writes `value` if the record still has `version` (`None`: does not exist), and removes
    /// the chunks that are then unused.
    async fn commit<T: Serialize>(
        &self,
        collection: &str,
        key: &str,
        version: Option<u64>,
        old: Option<Blob>,
        value: &T,
    ) -> Result<bool> {
        let (record, new) = self.pack(value).await?;
        let written = match version {
            Some(version) => {
                self.backend
                    .replace(collection, key, version, record)
                    .await?
            }
            None => self.backend.create(collection, key, record).await?,
        };
        if let Some(unused) = if written { old } else { new } {
            self.delete_blob(&unused).await?;
        }
        Ok(written)
    }

    /// Random, so that the writers that collided do not collide again.
    async fn pause(&self, attempt: u32) {
        self.retries.fetch_add(1, Ordering::Relaxed);
        let spread = u64::from(rand::random::<u8>()) % (u64::from(attempt.min(20)) + 1);
        tokio::time::sleep(Duration::from_millis(spread)).await;
    }

    fn contended() -> StoreError {
        StoreError::Backend("the record is changed too often: try again".into())
    }

    /// Every record of a collection.
    async fn all<T: DeserializeOwned>(&self, collection: &str) -> Result<Vec<(String, T)>> {
        let mut found = Vec::new();
        for (key, record) in self.backend.list(collection).await? {
            if let Some(value) = self.unpack(&record).await? {
                found.push((key, value));
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
