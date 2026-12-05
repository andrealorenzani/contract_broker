// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use super::*;
use crate::model::Engine;

async fn store() -> KvStore<MemoryBackend> {
    let info = DatabaseInfo {
        engine: Engine::Memory,
        host: String::new(),
        port: 0,
        name: None,
        user: String::new(),
    };
    KvStore::new(MemoryBackend::default(), info).await.unwrap()
}

async fn chunks(store: &KvStore<MemoryBackend>) -> usize {
    store.backend.list(BLOBS).await.unwrap().len()
}

// covers: REQ-062
#[tokio::test]
async fn large_records_are_split_reassembled_and_cleaned_up() {
    let store = store().await;
    for size in [CHUNK - 10, CHUNK, 2 * CHUNK + 5] {
        let text = "x".repeat(size);
        let wanted = text.clone();
        store
            .update::<String, ()>("c", "k", |value| {
                value.clone_from(&wanted);
                Ok((true, ()))
            })
            .await
            .unwrap();
        assert_eq!(store.read::<String>("c", "k").await.unwrap(), text);
        // The chunks of the replaced value are removed.
        let expected = if size + 2 < CHUNK {
            0
        } else {
            (size + 2).div_ceil(CHUNK)
        };
        assert_eq!(chunks(&store).await, expected, "{size}");
    }
    assert_eq!(store.all::<String>("c").await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_replacement_needs_the_version_it_read() {
    let store = store().await;
    let backend = &store.backend;
    assert!(backend.create("c", "k", b"a".to_vec()).await.unwrap());
    assert!(!backend.create("c", "k", b"b".to_vec()).await.unwrap());
    assert!(backend.replace("c", "k", 1, b"c".to_vec()).await.unwrap());
    assert!(!backend.replace("c", "k", 1, b"d".to_vec()).await.unwrap());
    assert!(!backend.replace("c", "no", 1, b"d".to_vec()).await.unwrap());
    let item = backend.get("c", "k").await.unwrap().unwrap();
    assert_eq!((item.value, item.version), (b"c".to_vec(), 2));
    // A refused change writes nothing.
    let refused = store
        .update::<String, ()>("c", "other", |_| Err(StoreError::LastAdmin))
        .await;
    assert!(matches!(refused, Err(StoreError::LastAdmin)));
    assert_eq!(backend.get("c", "other").await.unwrap(), None);
    // A record whose chunks are missing is an error, not an empty value.
    backend
        .put("c", "torn", br#"b{"id":"gone","chunks":1}"#.to_vec())
        .await
        .unwrap();
    assert!(store.read::<String>("c", "torn").await.is_err());
}
