// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The in-memory engine: a map in the process. Nothing survives a restart.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, MutexGuard, PoisonError},
};

use super::{Action, Item, KvBackend, Op};
use crate::store::Result;

type Collections = HashMap<String, BTreeMap<String, Item>>;

/// Records kept in memory.
#[derive(Debug, Default)]
pub struct MemoryBackend(Mutex<Collections>);

impl MemoryBackend {
    fn lock(&self) -> MutexGuard<'_, Collections> {
        // The lock is never held across code that can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl KvBackend for MemoryBackend {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        Ok(self
            .lock()
            .get(collection)
            .and_then(|items| items.get(key))
            .cloned())
    }

    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        self.lock()
            .entry(collection.to_owned())
            .or_default()
            .insert(key.to_owned(), Item { value, version: 1 });
        Ok(())
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        let mut all = self.lock();
        let items = all.entry(collection.to_owned()).or_default();
        if items.contains_key(key) {
            return Ok(false);
        }
        items.insert(key.to_owned(), Item { value, version: 1 });
        Ok(true)
    }

    async fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> Result<bool> {
        let mut all = self.lock();
        let item = all.get_mut(collection).and_then(|items| items.get_mut(key));
        Ok(match item {
            Some(item) if item.version == expected => {
                *item = Item {
                    value,
                    version: expected + 1,
                };
                true
            }
            _ => false,
        })
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        if let Some(items) = self.lock().get_mut(collection) {
            items.remove(key);
        }
        Ok(())
    }

    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        Ok(self
            .lock()
            .get(collection)
            .into_iter()
            .flat_map(|items| items.keys().cloned())
            .collect())
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        Ok(self
            .lock()
            .get(collection)
            .into_iter()
            .flatten()
            .map(|(key, item)| (key.clone(), item.value.clone()))
            .collect())
    }

    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        // One lock for the conditions and the changes.
        let mut all = self.lock();
        let holds = ops.iter().all(|op| {
            let found = all.get(&op.collection).and_then(|items| items.get(&op.key));
            match op.action {
                Action::Check(at) | Action::Replace(at, _) | Action::DeleteAt(at) => {
                    found.is_some_and(|item| item.version == at)
                }
                Action::Create(_) => found.is_none(),
                Action::Put(_) | Action::Delete => true,
            }
        });
        if !holds {
            return Ok(false);
        }
        for op in ops {
            let items = all.entry(op.collection).or_default();
            match op.action {
                Action::Check(_) => {}
                Action::Create(value) | Action::Put(value) => {
                    items.insert(op.key, Item { value, version: 1 });
                }
                Action::Replace(at, value) => {
                    let version = at + 1;
                    items.insert(op.key, Item { value, version });
                }
                Action::Delete | Action::DeleteAt(_) => {
                    items.remove(&op.key);
                }
            }
        }
        Ok(true)
    }
}
