// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The store of whichever engine was chosen: every call is handed to it.

use std::time::Duration;

use serde_json::Value;

use chrono::{DateTime, Utc};

#[cfg(feature = "mysql")]
use super::mysql::MySqlStore;
#[cfg(feature = "postgres")]
use super::postgres::PgStore;
#[cfg(feature = "sqlite")]
use super::sqlite::SqliteStore;
use super::{
    Access, AccountStore, ActiveClients, Actor, AdminStore, AuditEvent, AuditKind, BadgePair,
    Consumer, Credentials, DatabaseStatus, Deployment, DocumentKind, FailedRun, FaultEvent,
    HistoryStore, MapStore, NewRun, NewSession, Publication, Registration, Result, RetentionPolicy,
    RetentionStore, Run, SecurityStore, ServiceInfo, SessionRecord, Store, TeamOverview, TokenInfo,
    User, VersionInfo,
    kv::{AnyKv, KvStore},
};
use crate::{
    map::{AffectedComponent, Fault, MapData},
    model::{
        Environment, FaultDetails, ProviderName, Role, ServiceName, TeamName, Username, Version,
    },
    throttle::Throttle,
};

/// A connected store of one engine.
#[derive(Debug)]
pub enum AnyStore {
    /// PostgreSQL.
    #[cfg(feature = "postgres")]
    Postgres(PgStore),
    /// MySQL.
    #[cfg(feature = "mysql")]
    Mysql(MySqlStore),
    /// SQLite.
    #[cfg(feature = "sqlite")]
    Sqlite(SqliteStore),
    /// Redis, DynamoDB, Cassandra or memory.
    Kv(KvStore<AnyKv>),
}

#[cfg(feature = "postgres")]
impl From<PgStore> for AnyStore {
    fn from(store: PgStore) -> Self {
        Self::Postgres(store)
    }
}

#[cfg(feature = "mysql")]
impl From<MySqlStore> for AnyStore {
    fn from(store: MySqlStore) -> Self {
        Self::Mysql(store)
    }
}

#[cfg(feature = "sqlite")]
impl From<SqliteStore> for AnyStore {
    fn from(store: SqliteStore) -> Self {
        Self::Sqlite(store)
    }
}

impl From<KvStore<AnyKv>> for AnyStore {
    fn from(store: KvStore<AnyKv>) -> Self {
        Self::Kv(store)
    }
}

macro_rules! each {
    ($self:ident, $store:ident => $call:expr) => {
        match $self {
            #[cfg(feature = "postgres")]
            AnyStore::Postgres($store) => $call,
            #[cfg(feature = "mysql")]
            AnyStore::Mysql($store) => $call,
            #[cfg(feature = "sqlite")]
            AnyStore::Sqlite($store) => $call,
            AnyStore::Kv($store) => $call,
        }
    };
}

/// Every trait method hands the call to the engine's store.
macro_rules! forward {
    ($trait:ident { $(fn $name:ident($($arg:ident: $type:ty),*) -> $out:ty;)* }) => {
        $(
            async fn $name(&self, $($arg: $type),*) -> Result<$out> {
                each!(self, store => $trait::$name(store, $($arg),*).await)
            }
        )*
    };
}

impl AnyStore {
    /// Closes the connections.
    pub async fn close(&self) {
        match self {
            #[cfg(feature = "postgres")]
            Self::Postgres(store) => store.close().await,
            #[cfg(feature = "mysql")]
            Self::Mysql(store) => store.close().await,
            #[cfg(feature = "sqlite")]
            Self::Sqlite(store) => store.close().await,
            Self::Kv(_) => {}
        }
    }
}

impl Store for AnyStore {
    fn database_status(&self) -> DatabaseStatus {
        each!(self, store => store.database_status())
    }

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        each!(self, store => store
            .publish(service, version, publication, document, token_id)
            .await)
    }

    forward!(Store {
        fn ping() -> ();
        fn access(token_hash: &[u8], service: &str) -> Option<Access>;
        fn deploy(service: &ServiceName, environment: &Environment, version: &Version,
                  token_id: i64) -> ();
        fn register(
            service: &ServiceName,
            alias: Option<&ServiceName>,
            token_id: i64
        ) -> Registration;
        fn services() -> Vec<ServiceInfo>;
        fn service_exists(service: &ServiceName) -> bool;
        fn versions(service: &ServiceName) -> Vec<VersionInfo>;
        fn document(service: &ServiceName, version: &str, kind: DocumentKind) -> Option<Value>;
        fn external(service: &ServiceName, version: &Version, provider: &ProviderName)
            -> Option<Value>;
        fn deployments(service: &ServiceName) -> Vec<Deployment>;
        fn deployed_version(service: &ServiceName, environment: &Environment) -> Option<String>;
        fn latest_endpoints_version(service: &ServiceName) -> Option<String>;
        fn consumers(provider: &ServiceName, environment: &Environment) -> Vec<Consumer>;
        fn clients_of(service: &ServiceName) -> Vec<ActiveClients>;
        fn callers_of(provider: &ServiceName) -> Vec<ActiveClients>;
        fn add_run(service: &ServiceName, version: &Version, run: &NewRun, token_id: i64) -> i64;
        fn runs(service: &ServiceName, limit: i64) -> Vec<Run>;
        fn runs_page(service: &ServiceName, offset: i64, limit: i64) -> (Vec<Run>, i64);
        fn badge_pairs(service: &ServiceName) -> Vec<BadgePair>;
        fn import_endpoints(service: &ServiceName, version: &Version, document: &Value,
                            username: &str) -> ();
    });
}

impl AdminStore for AnyStore {
    forward!(AdminStore {
        fn add_team(team: &TeamName) -> ();
        fn add_token(team: &TeamName, token_hash: &[u8]) -> i64;
        fn revoke_token(id: i64) -> bool;
        fn tokens() -> Vec<TokenInfo>;
        fn teams() -> Vec<TeamOverview>;
        fn remove_team(team: &TeamName, actor: &Actor) -> ();
        fn assign_service(service: &ServiceName, team: &TeamName, actor: &Actor) -> ();
        fn replace_token(team: &TeamName, token_hash: &[u8]) -> i64;
        fn revoke_team_token(team: &TeamName) -> bool;
        fn team_of_token(token_id: i64) -> Option<String>;
    });
}

impl AccountStore for AnyStore {
    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        each!(self, store => store.create_session(session).await)
    }

    forward!(AccountStore {
        fn create_user(username: &Username, password_hash: &str, role: Role) -> ();
        fn add_user(username: &Username, password_hash: &str, role: Role) -> ();
        fn credentials(username: &Username) -> Option<Credentials>;
        fn users() -> Vec<User>;
        fn set_role(username: &Username, role: Role) -> ();
        fn set_disabled(username: &Username, disabled: bool) -> ();
        fn set_temporary_password(username: &Username, password_hash: &str) -> ();
        fn change_password(user_id: i64, session_id: i64, old_hash: &str, new_hash: &str) -> bool;
        fn session(token_hash: &[u8]) -> Option<SessionRecord>;
        fn touch_session(id: i64) -> ();
        fn delete_session(id: i64) -> ();
        fn purge_sessions(idle: Duration) -> ();
        fn bootstrap_admin(username: &Username, password_hash: &str) -> bool;
    });
}

impl MapStore for AnyStore {
    async fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> Result<()> {
        each!(self, store => store.declare_outage(service, actor, affected).await)
    }

    forward!(MapStore {
        fn set_alias(service: &ServiceName, alias: Option<&ServiceName>, token_id: Option<i64>) -> ();
        fn resolve_name(name: &ServiceName) -> Option<ServiceName>;
        fn map_data() -> MapData;
        fn faults() -> Vec<Fault>;
        fn set_fault(service: &ServiceName, actor: &Actor, details: &FaultDetails) -> ();
        fn clear_fault(service: &ServiceName, actor: &Actor) -> bool;
    });
}

impl HistoryStore for AnyStore {
    forward!(HistoryStore {
        fn fault_events(service: Option<&ServiceName>, before: Option<&str>, limit: i64)
            -> Vec<FaultEvent>;
        fn failed_runs(service: Option<&ServiceName>, before: Option<i64>, limit: i64)
            -> Vec<FailedRun>;
    });
}

impl SecurityStore for AnyStore {
    async fn attempt(&self, key: &str, rule: &Throttle, now: DateTime<Utc>) -> Result<bool> {
        each!(self, store => store.attempt(key, rule, now).await)
    }

    forward!(SecurityStore {
        fn forgive_attempt(key: &str, rule: &Throttle) -> ();
        fn forget_attempts(key: &str) -> ();
        fn add_audit(event: &AuditEvent) -> ();
        fn audit_events(kind: Option<AuditKind>, before: Option<&str>, limit: i64)
            -> Vec<AuditEvent>;
        fn purge(min_age: Duration) -> u64;
    });
}

impl RetentionStore for AnyStore {
    forward!(RetentionStore {
        fn retention_policy() -> RetentionPolicy;
        fn set_retention_policy(policy: &RetentionPolicy) -> ();
        fn prune_runs(before: DateTime<Utc>, keep: u32, batch: u32) -> u64;
        fn prune_history(before: DateTime<Utc>, batch: u32) -> u64;
    });
}
