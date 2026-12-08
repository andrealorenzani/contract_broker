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

// covers: REQ-182, REQ-193
#[tokio::test]
async fn the_summaries_are_made_from_the_stored_runs_and_publications_keep_their_token() {
    let mut old = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    for script in [
        include_str!("../../migrations/sqlite/0001_init.sql"),
        include_str!("../../migrations/sqlite/0002_owners.sql"),
        include_str!("../../migrations/sqlite/0003_archive.sql"),
        include_str!("../../migrations/sqlite/0004_security.sql"),
        include_str!("../../migrations/sqlite/0005_digests.sql"),
        include_str!("../../migrations/sqlite/0006_fault_details.sql"),
        "INSERT INTO teams (name) VALUES ('t');
         INSERT INTO api_tokens (team_id, token_hash, created_at) VALUES (1, x'01', 1);
         INSERT INTO services (name, created_at) VALUES ('shop', 1);
         INSERT INTO service_versions (service, version, created_at) VALUES ('shop', '1', 1);
         INSERT INTO publications (service, version, kind, token_id, published_at)
         VALUES ('shop', '1', 'endpoints', 1, 7);
         INSERT INTO verification_runs
             (id, service, version, environment, outcome, token_id, created_at)
         VALUES (1, 'shop', '1', 'prod', 'fail', 1, 10), (2, 'shop', '1', 'dev', 'pass', 1, 20);
         INSERT INTO verification_findings
             (run_id, check_name, status, consumer, provider, message)
         VALUES (1, 'broken_contract', 'fail', 'shop', 'pay', 'm'),
                (1, 'broken_contract', 'fail', 'shop', 'mail', 'm'),
                (2, 'broken_contract', 'pass', 'shop', 'pay', 'm'),
                (2, 'broken_contract', 'warn', 'shop', 'pay', 'm'),
                (2, 'broken_contract', 'fail', 'not a name', 'pay', 'm'),
                (2, 'broken_contract', 'fail', NULL, 'pay', 'm');",
        include_str!("../../migrations/sqlite/0007_retention.sql"),
        include_str!("../../migrations/sqlite/0008_publisher.sql"),
    ] {
        sqlx::raw_sql(script).execute(&mut old).await.unwrap();
    }
    let summaries: Vec<(String, String, i64, bool, i64)> = sqlx::query_as(
        "SELECT consumer, provider, run_id, failed, created_at FROM verification_latest
          ORDER BY provider",
    )
    .fetch_all(&mut old)
    .await
    .unwrap();
    // The later run of each pair, whatever its environment.
    assert_eq!(
        summaries,
        [
            ("shop".to_owned(), "mail".to_owned(), 1, true, 10),
            ("shop".to_owned(), "pay".to_owned(), 2, false, 20),
        ]
    );
    let kept: Vec<(Option<i64>, Option<i64>, i64)> =
        sqlx::query_as("SELECT token_id, account_id, published_at FROM publications")
            .fetch_all(&mut old)
            .await
            .unwrap();
    assert_eq!(kept, [(Some(1), None, 7)]);
}
