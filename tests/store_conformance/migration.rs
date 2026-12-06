// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The upgrade of an existing SQLite database from grants to owners.

use sqlx::{Connection, SqliteConnection};

// covers: REQ-072
#[tokio::test]
async fn grants_become_ownership_in_a_sqlite_database() {
    let mut old = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    for script in [
        include_str!("../../migrations/sqlite/0001_init.sql"),
        "INSERT INTO teams (name) VALUES ('first'), ('second');
         INSERT INTO services (name, created_at) VALUES ('shared', 1), ('alone', 1), ('nobody', 1);
         INSERT INTO team_services (team_id, service)
         VALUES (2, 'shared'), (1, 'shared'), (2, 'alone');",
        include_str!("../../migrations/sqlite/0002_owners.sql"),
    ] {
        sqlx::raw_sql(script).execute(&mut old).await.unwrap();
    }
    let owners: Vec<(String, Option<i64>)> =
        sqlx::query_as("SELECT name, team_id FROM services ORDER BY name")
            .fetch_all(&mut old)
            .await
            .unwrap();
    assert_eq!(
        owners,
        [
            ("alone".to_owned(), Some(2)),
            ("nobody".to_owned(), None),
            ("shared".to_owned(), Some(1)),
        ]
    );
}
