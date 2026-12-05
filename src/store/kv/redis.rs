// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Redis: each record is a hash with its value and version, and each collection a set of its
//! keys. Every key starts with the namespace. `KEYS` is never used.

use redis::{
    AsyncCommands, Client, IntoConnectionInfo, RedisError, Script,
    aio::{ConnectionManager, ConnectionManagerConfig},
};

use super::{Item, KvBackend};
use crate::store::{Result, StoreError};

const CREATE: &str = "if redis.call('EXISTS', KEYS[1]) == 1 then return 0 end
redis.call('HSET', KEYS[1], 'v', ARGV[1], 'n', 1)
redis.call('SADD', KEYS[2], ARGV[2])
return 1";

const REPLACE: &str = "if redis.call('HGET', KEYS[1], 'n') ~= ARGV[2] then return 0 end
redis.call('HSET', KEYS[1], 'v', ARGV[1], 'n', tonumber(ARGV[2]) + 1)
return 1";

/// Records in a Redis server.
#[derive(Clone)]
pub struct RedisBackend {
    connection: ConnectionManager,
    namespace: String,
}

impl std::fmt::Debug for RedisBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisBackend")
            .field("namespace", &self.namespace)
            .finish_non_exhaustive()
    }
}

fn failure(error: RedisError) -> StoreError {
    // The server may echo a command; only its category and code are kept.
    if error.code() == Some("NOPERM") {
        return StoreError::Backend(
            "the account has no permission: it needs read, write and script commands on the \
             keys of the namespace"
                .into(),
        );
    }
    StoreError::Backend(format!("Redis: {}", error.category()))
}

impl RedisBackend {
    /// Connects to the server of this address; the namespace prefixes every key.
    pub async fn connect(address: impl IntoConnectionInfo, namespace: &str) -> Result<Self> {
        // Several TLS libraries are linked: the one for `rediss` must be chosen. A second
        // call keeps the first choice.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = Client::open(address).map_err(failure)?;
        let config = ConnectionManagerConfig::new().set_number_of_retries(1);
        let connection = ConnectionManager::new_with_config(client, config)
            .await
            .map_err(failure)?;
        Ok(Self {
            connection,
            namespace: namespace.to_owned(),
        })
    }

    fn record(&self, collection: &str, key: &str) -> String {
        format!("{}:r:{collection}:{key}", self.namespace)
    }

    fn index(&self, collection: &str) -> String {
        format!("{}:c:{collection}", self.namespace)
    }
}

impl KvBackend for RedisBackend {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        let mut connection = self.connection.clone();
        let (value, version): (Option<Vec<u8>>, Option<u64>) = connection
            .hmget(self.record(collection, key), &["v", "n"])
            .await
            .map_err(failure)?;
        Ok(value
            .zip(version)
            .map(|(value, version)| Item { value, version }))
    }

    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        let mut connection = self.connection.clone();
        let _: () = redis::pipe()
            .atomic()
            .cmd("HSET")
            .arg(self.record(collection, key))
            .arg("v")
            .arg(value)
            .arg("n")
            .arg(1)
            .sadd(self.index(collection), key)
            .query_async(&mut connection)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        let mut connection = self.connection.clone();
        let done: i64 = Script::new(CREATE)
            .key(self.record(collection, key))
            .key(self.index(collection))
            .arg(value)
            .arg(key)
            .invoke_async(&mut connection)
            .await
            .map_err(failure)?;
        Ok(done == 1)
    }

    async fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> Result<bool> {
        let mut connection = self.connection.clone();
        let done: i64 = Script::new(REPLACE)
            .key(self.record(collection, key))
            .arg(value)
            .arg(expected)
            .invoke_async(&mut connection)
            .await
            .map_err(failure)?;
        Ok(done == 1)
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        let mut connection = self.connection.clone();
        let _: () = redis::pipe()
            .atomic()
            .del(self.record(collection, key))
            .srem(self.index(collection), key)
            .query_async(&mut connection)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let mut connection = self.connection.clone();
        let mut keys: Vec<String> = Vec::new();
        let mut cursor = 0_u64;
        loop {
            let (next, page): (u64, Vec<String>) = redis::cmd("SSCAN")
                .arg(self.index(collection))
                .arg(cursor)
                .arg("COUNT")
                .arg(500)
                .query_async(&mut connection)
                .await
                .map_err(failure)?;
            keys.extend(page);
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        // A scan may return a key twice.
        keys.sort_unstable();
        keys.dedup();
        let mut found = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(item) = self.get(collection, &key).await? {
                found.push((key, item.value));
            }
        }
        Ok(found)
    }
}
