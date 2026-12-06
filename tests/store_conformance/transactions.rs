// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The transaction of every key-value engine: all of it or nothing.

use contract_broker::store::kv::{Action, KvBackend, Op};
use futures_util::future::join_all;

const A: (&str, &str) = ("meta", "tx-a");
const B: (&str, &str) = ("runs/tx", "b");
const C: (&str, &str) = ("events/tx", "c");

fn op(at: (&str, &str), action: Action) -> Op {
    Op::new(at.0, at.1, action)
}

async fn read(backend: &impl KvBackend, at: (&str, &str)) -> Option<(Vec<u8>, u64)> {
    let item = backend.get(at.0, at.1).await.unwrap();
    item.map(|item| (item.value, item.version))
}

fn bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

// covers: REQ-031, REQ-062
pub async fn run(backend: &impl KvBackend) {
    let created = backend
        .transact(vec![
            op(A, Action::Create(bytes("a1"))),
            op(B, Action::Put(bytes("b1"))),
        ])
        .await
        .unwrap();
    assert!(created);
    assert_eq!(read(backend, A).await, Some((bytes("a1"), 1)));
    assert_eq!(
        backend.list(B.0).await.unwrap(),
        [(B.1.to_owned(), bytes("b1"))]
    );
    // One condition that does not hold, in each form: nothing is written.
    for refused in [
        Action::Check(9),
        Action::Create(bytes("again")),
        Action::Replace(9, bytes("a9")),
        Action::DeleteAt(9),
    ] {
        let done = backend
            .transact(vec![
                op(C, Action::Put(bytes("c1"))),
                op(B, Action::Delete),
                op(A, refused.clone()),
            ])
            .await
            .unwrap();
        assert!(!done, "{refused:?}");
        assert_eq!(read(backend, A).await, Some((bytes("a1"), 1)));
        assert_eq!(read(backend, B).await, Some((bytes("b1"), 1)));
        assert_eq!(read(backend, C).await, None);
    }
    // Records as large as the store writes them.
    let large = vec![7; 290_000];
    let done = backend
        .transact(vec![
            Op::new("meta", "tx-large", Action::Put(large.clone())),
            Op::new("runs/large", "1", Action::Put(large.clone())),
        ])
        .await
        .unwrap();
    assert!(done);
    assert_eq!(read(backend, ("runs/large", "1")).await.unwrap().0, large);
    // A check changes nothing; the rest is applied with it.
    let done = backend
        .transact(vec![
            op(A, Action::Check(1)),
            op(B, Action::DeleteAt(1)),
            op(C, Action::Create(bytes("c1"))),
        ])
        .await
        .unwrap();
    assert!(done);
    assert_eq!(read(backend, A).await, Some((bytes("a1"), 1)));
    assert_eq!(read(backend, B).await, None);
    assert!(backend.list(B.0).await.unwrap().is_empty());
    // Of several replacements of one version at most one wins, with its other step.
    let racers = (0..6).map(|n| async move {
        let key = n.to_string();
        let steps = vec![
            op(A, Action::Replace(1, bytes(&key))),
            Op::new("events/race", &key, Action::Put(bytes("won"))),
        ];
        backend.transact(steps).await.unwrap()
    });
    let won = join_all(racers)
        .await
        .into_iter()
        .filter(|won| *won)
        .count();
    assert!(won <= 1, "{won}");
    assert_eq!(backend.list("events/race").await.unwrap().len(), won);
    assert_eq!(read(backend, A).await.unwrap().1, 1 + won as u64);
    // A plain deletion of a record written by a transaction takes effect.
    backend.delete(C.0, C.1).await.unwrap();
    assert_eq!(read(backend, C).await, None);
}
