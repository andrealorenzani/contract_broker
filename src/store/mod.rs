// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Storage traits and the records they exchange. [`engine::AnyStore`] is one of the engines.

mod accounts;
pub mod backend;
pub mod engine;
mod history;
pub mod kv;
mod map;
#[cfg(feature = "mysql")]
pub mod mysql;
#[cfg(feature = "postgres")]
pub mod postgres;
pub mod provision;
mod retention;
mod security;
#[cfg(feature = "sqlite")]
pub mod sqlite;

use std::{future::Future, time::Duration};

pub use accounts::{AccountStore, Credentials, NewSession, SessionRecord, User};
use chrono::{DateTime, Utc};
pub use engine::AnyStore;
pub use history::{
    Actor, EventKind, FailedRun, FaultEvent, HISTORY_DEFAULT, HISTORY_MAX, HistoryStore,
};
pub use map::MapStore;
pub use retention::{RetentionPolicy, RetentionStore};
pub use security::{AuditEvent, AuditKind, ORPHAN_AGE, SecurityStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(feature = "postgres")]
use sqlx::postgres::PgConnectOptions;

use crate::model::{Engine, Environment, ProviderName, ServiceName, TeamName, Version};

/// A failure of the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A referenced team, service or version does not exist.
    #[error("unknown {0}")]
    Unknown(&'static str),
    /// The row to create already exists.
    #[error("{0} already exists")]
    Exists(&'static str),
    /// The change would leave no enabled administrator.
    #[error("the last enabled administrator cannot be demoted or disabled")]
    LastAdmin,
    /// No database is connected.
    #[error("no database is connected")]
    NoDatabase,
    /// The name or alias belongs to another service.
    #[error("'{0}' is already the name or the alias of another service")]
    NameTaken(String),
    /// The service belongs to another team than the writer, or to none.
    #[error("the service belongs to another team")]
    NotOwner,
    /// An engine other than the SQL ones failed, or a database could not be prepared.
    #[error("database error: {0}")]
    Backend(String),
    /// The database failed.
    #[cfg(feature = "sql")]
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    /// The embedded migrations could not be applied.
    #[cfg(feature = "sql")]
    #[error("database migration failed: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

/// Result of a store operation.
pub type Result<T> = std::result::Result<T, StoreError>;

/// Connection settings of the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolSettings {
    /// Largest number of connections.
    pub max_connections: u32,
    /// Longest time a statement may run.
    pub statement_timeout: Duration,
    /// Longest wait for a free connection.
    pub acquire_timeout: Duration,
}

impl Default for PoolSettings {
    fn default() -> Self {
        Self {
            max_connections: 10,
            statement_timeout: Duration::from_secs(30),
            acquire_timeout: Duration::from_secs(10),
        }
    }
}

/// The facts about a database that may be shown: never the password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatabaseInfo {
    /// Engine.
    pub engine: Engine,
    /// Host.
    pub host: String,
    /// Port.
    pub port: u16,
    /// Database name.
    pub name: Option<String>,
    /// User.
    pub user: String,
}

impl DatabaseInfo {
    /// The facts of these connection options.
    #[cfg(feature = "postgres")]
    pub fn of(options: &PgConnectOptions) -> Self {
        Self {
            engine: Engine::Postgres,
            host: options.get_host().to_owned(),
            port: options.get_port(),
            name: options.get_database().map(str::to_owned),
            user: options.get_username().to_owned(),
        }
    }

    /// The database in a few words, for a signed-in reader.
    pub fn label(&self) -> String {
        let name = self.name.as_deref().unwrap_or("-");
        match self.engine {
            Engine::Memory => "memory (no database server)".to_owned(),
            Engine::Sqlite => format!("SQLite file {name}"),
            Engine::Dynamodb => format!("DynamoDB {} {name}", self.host),
            _ if self.user.is_empty() => {
                format!("{} {}:{}/{name}", self.engine, self.host, self.port)
            }
            _ => format!(
                "{} {}@{}:{}/{name}",
                self.engine, self.user, self.host, self.port
            ),
        }
    }
}

/// Whether a database is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DatabaseStatus {
    /// Connected to this database.
    Connected(DatabaseInfo),
    /// No database, and why.
    NotConnected {
        /// In words.
        reason: String,
    },
}

/// What one caller is shown of the database (ADR-085): anyone learns whether one is connected;
/// only a signed-in caller learns which one, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatabaseView {
    /// Whether a database is connected.
    pub connected: bool,
    /// Host, port, name and user; never for an anonymous caller.
    #[serde(flatten)]
    pub details: Option<DatabaseInfo>,
    /// Why there is no database; it can name the server, so never for an anonymous caller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl DatabaseView {
    /// The view of this status.
    pub fn of(status: DatabaseStatus, signed_in: bool) -> Self {
        let (connected, details, reason) = match status {
            DatabaseStatus::Connected(info) => (true, Some(info), None),
            DatabaseStatus::NotConnected { reason } => (false, None, Some(reason)),
        };
        Self {
            connected,
            details: details.filter(|_| signed_in),
            reason: reason.filter(|_| signed_in),
        }
    }
}

/// Which definition of a service version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    /// The OpenAPI document of the exposed endpoints.
    Endpoints,
    /// The client definition (outgoing calls).
    Clients,
}

/// What a publication writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Publication {
    /// Endpoint definition.
    Endpoints,
    /// Client definition.
    Clients,
    /// API definition of an external provider, owned by the consuming service.
    External(ProviderName),
}

impl Publication {
    /// What was published, as the audit history says it.
    pub(crate) fn words(&self) -> String {
        match self {
            Self::Endpoints => "endpoints".to_owned(),
            Self::Clients => "clients".to_owned(),
            Self::External(provider) => format!("file for {provider}"),
        }
    }
}

/// Who makes a publication: a build with its team token, or a signed-in account that imports a
/// file in the browser.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Writing<'a> {
    Token(i64),
    Account(&'a str),
}

/// What the store knows about a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    /// Identifier of the token, kept with every write.
    pub token_id: i64,
    /// The administrator revoked the token.
    pub revoked: bool,
    /// The requested service is in the broker.
    pub known: bool,
    /// The requested service belongs to the team of the token.
    pub owned: bool,
}

/// What a registration did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// The service is new, or had no team, and now belongs to the team of the token.
    Registered,
    /// The team of the token already owned the service.
    Owned,
    /// Another team owns the service: nothing changed.
    OtherTeam,
}

/// A service in a listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    /// Service name.
    pub name: String,
    /// First time the broker heard of it.
    pub created_at: DateTime<Utc>,
    /// The team that owns it.
    pub team: Option<String>,
}

/// A version of a service in a listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    /// Version.
    pub version: String,
    /// First publication.
    pub created_at: DateTime<Utc>,
    /// Last publication of the endpoint definition.
    pub endpoints_published_at: Option<DateTime<Utc>>,
    /// Last publication of the client definition.
    pub clients_published_at: Option<DateTime<Utc>>,
}

/// The version deployed to an environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    /// Environment.
    pub environment: String,
    /// Deployed version.
    pub version: String,
    /// When it was recorded.
    pub deployed_at: DateTime<Utc>,
}

/// The client definition of a consumer, at the version chosen for an environment.
#[derive(Debug, Clone, PartialEq)]
pub struct Consumer {
    /// Consumer service.
    pub service: String,
    /// Chosen version.
    pub version: String,
    /// The version is deployed to the environment (otherwise it is the latest published one).
    pub deployed: bool,
    /// Its client definition.
    pub definition: Value,
}

/// A client definition shown on the web page: the latest version of a service, or a deployed one.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveClients {
    /// Service that makes the calls.
    pub service: String,
    /// Its version.
    pub version: String,
    /// It is the latest published version with a client definition.
    pub latest: bool,
    /// Environments it is deployed to.
    pub environments: Vec<String>,
    /// The client definition.
    pub definition: Value,
}

/// Outcome of a run, and status of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The check passed.
    Pass,
    /// A problem the team chose to only warn about.
    Warn,
    /// A problem that fails the build.
    Fail,
}

impl Status {
    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }

    #[cfg(feature = "sql")]
    pub(crate) fn from_db(value: &str) -> Self {
        match value {
            "pass" => Self::Pass,
            "warn" => Self::Warn,
            // The column only accepts the three names: anything else would be corruption.
            _ => Self::Fail,
        }
    }
}

/// The checks of a verification run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// A call or a consumer does not match the definition of its counterpart.
    BrokenContract,
    /// A call without a provider name.
    UnannotatedCall,
    /// A call that cannot be read statically.
    UnresolvedCall,
    /// A provider without a definition that is not declared external.
    UndeclaredProvider,
    /// The broker could not be reached.
    UnreachableBroker,
    /// A provider that the broker has no definition of and no build file gives: a warning, never
    /// a failure.
    ProviderNotDefined,
}

impl Check {
    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BrokenContract => "broken_contract",
            Self::UnannotatedCall => "unannotated_call",
            Self::UnresolvedCall => "unresolved_call",
            Self::UndeclaredProvider => "undeclared_provider",
            Self::UnreachableBroker => "unreachable_broker",
            Self::ProviderNotDefined => "provider_not_defined",
        }
    }
}

/// One finding of a verification run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// The check that produced it.
    pub check: Check,
    /// Its status.
    pub status: Status,
    /// Consumer service.
    #[serde(default)]
    pub consumer: Option<String>,
    /// Provider.
    #[serde(default)]
    pub provider: Option<String>,
    /// The call, such as `GET /orders/{id}`.
    #[serde(default)]
    pub call: Option<String>,
    /// Version of the counterpart that was used.
    #[serde(default)]
    pub counterpart_version: Option<String>,
    /// Explanation.
    pub message: String,
}

/// A verification run to store.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NewRun {
    /// Environment that was checked.
    pub environment: Environment,
    /// Outcome of the run.
    pub outcome: Status,
    /// Findings, passing ones included.
    pub findings: Vec<Finding>,
}

/// A stored verification run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    /// Identifier.
    pub id: i64,
    /// Verified version.
    pub version: String,
    /// Environment that was checked.
    pub environment: String,
    /// Outcome.
    pub outcome: Status,
    /// When the broker received it.
    pub created_at: DateTime<Utc>,
    /// Findings.
    pub findings: Vec<Finding>,
}

impl Check {
    #[cfg(feature = "sql")]
    pub(crate) fn from_db(value: &str) -> Self {
        match value {
            "unannotated_call" => Self::UnannotatedCall,
            "unresolved_call" => Self::UnresolvedCall,
            "undeclared_provider" => Self::UndeclaredProvider,
            "unreachable_broker" => Self::UnreachableBroker,
            "provider_not_defined" => Self::ProviderNotDefined,
            _ => Self::BrokenContract,
        }
    }
}

/// A token in the administrator's listing. It never carries the token or its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    /// Identifier used to revoke it.
    pub id: i64,
    /// Team.
    pub team: String,
    /// Creation time.
    pub created_at: DateTime<Utc>,
    /// Revocation time.
    pub revoked_at: Option<DateTime<Utc>>,
}

/// Definitions, deployments and verification results.
///
/// A write that carries a token is checked and made in one step: it fails with
/// `Unknown("token")` when the token is not active (or its team was removed),
/// `Unknown("service")` when the service is not in the broker, and [`StoreError::NotOwner`] when
/// the team of the token does not own it. No write lands after a removal or a reassignment.
pub trait Store: Send + Sync + 'static {
    /// The database behind the store.
    fn database_status(&self) -> DatabaseStatus;

    /// A cheap read that tells whether the database answers.
    fn ping(&self) -> impl Future<Output = Result<()>> + Send;

    /// Looks a token up by its hash and tells whether its team owns `service`.
    fn access(
        &self,
        token_hash: &[u8],
        service: &str,
    ) -> impl Future<Output = Result<Option<Access>>> + Send;

    /// Registers a service to the team of an active token, creating it or claiming an unowned
    /// one, and sets the alias when one is given; all or nothing. Fails with
    /// `Unknown("token")` when the token is not active.
    fn register(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: i64,
    ) -> impl Future<Output = Result<Registration>> + Send;

    /// Stores a document (the last publication wins) and records the publication, in one
    /// transaction.
    fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Records the version deployed to an environment; the version must have been published.
    fn deploy(
        &self,
        service: &ServiceName,
        environment: &Environment,
        version: &Version,
        token_id: i64,
    ) -> impl Future<Output = Result<()>> + Send;

    /// All services, by name.
    fn services(&self) -> impl Future<Output = Result<Vec<ServiceInfo>>> + Send;

    /// Whether the broker knows the service.
    fn service_exists(&self, service: &ServiceName) -> impl Future<Output = Result<bool>> + Send;

    /// Versions of a service, latest first.
    fn versions(
        &self,
        service: &ServiceName,
    ) -> impl Future<Output = Result<Vec<VersionInfo>>> + Send;

    /// A stored definition.
    fn document(
        &self,
        service: &ServiceName,
        version: &str,
        kind: DocumentKind,
    ) -> impl Future<Output = Result<Option<Value>>> + Send;

    /// The definition of an external provider attached to a consumer version.
    fn external(
        &self,
        service: &ServiceName,
        version: &Version,
        provider: &ProviderName,
    ) -> impl Future<Output = Result<Option<Value>>> + Send;

    /// Deployments of a service, by environment.
    fn deployments(
        &self,
        service: &ServiceName,
    ) -> impl Future<Output = Result<Vec<Deployment>>> + Send;

    /// Version of a service deployed to an environment.
    fn deployed_version(
        &self,
        service: &ServiceName,
        environment: &Environment,
    ) -> impl Future<Output = Result<Option<String>>> + Send;

    /// Latest version (by first publication) that has an endpoint definition.
    fn latest_endpoints_version(
        &self,
        service: &ServiceName,
    ) -> impl Future<Output = Result<Option<String>>> + Send;

    /// For every service, the client definition of its version deployed to the environment, else
    /// of its latest version, kept when that definition calls `provider`.
    fn consumers(
        &self,
        provider: &ServiceName,
        environment: &Environment,
    ) -> impl Future<Output = Result<Vec<Consumer>>> + Send;

    /// Latest and deployed client definitions of one service.
    fn clients_of(
        &self,
        service: &ServiceName,
    ) -> impl Future<Output = Result<Vec<ActiveClients>>> + Send;

    /// Latest and deployed client definitions, of any service, that call `provider`.
    fn callers_of(
        &self,
        provider: &ServiceName,
    ) -> impl Future<Output = Result<Vec<ActiveClients>>> + Send;

    /// Stores a verification run and returns its identifier.
    fn add_run(
        &self,
        service: &ServiceName,
        version: &Version,
        run: &NewRun,
        token_id: i64,
    ) -> impl Future<Output = Result<i64>> + Send;

    /// The latest runs of a service, newest first.
    fn runs(
        &self,
        service: &ServiceName,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<Run>>> + Send;

    /// A part of the runs of a service, newest first, and how many it has in all.
    fn runs_page(
        &self,
        service: &ServiceName,
        offset: i64,
        limit: i64,
    ) -> impl Future<Output = Result<(Vec<Run>, i64)>> + Send;

    /// For each consumer with a run left, whether its latest run against the service (named by
    /// its name or alias) failed.
    fn badge_pairs(
        &self,
        service: &ServiceName,
    ) -> impl Future<Output = Result<Vec<BadgePair>>> + Send;

    /// Stores the endpoint definition a signed-in account imports, as [`Self::publish`] does,
    /// creating a service the broker does not know, with no team. Who may do it is decided by
    /// the caller.
    fn import_endpoints(
        &self,
        service: &ServiceName,
        version: &Version,
        document: &Value,
        username: &str,
    ) -> impl Future<Output = Result<()>> + Send;
}

/// The latest verification of a consumer against a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgePair {
    /// The consumer.
    pub consumer: String,
    /// Its latest run had a failing check for the pair.
    pub failed: bool,
}

/// A team on the configuration page. It never carries a token or its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TeamOverview {
    /// Team name.
    pub name: String,
    /// The team was removed; its name stays reserved.
    pub removed: bool,
    /// Services registered to it.
    pub services: Vec<String>,
    /// Its active token.
    pub token: Option<ActiveToken>,
}

/// The active token of a team, without its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActiveToken {
    /// Identifier.
    pub id: i64,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// Everything the broker service needs from its storage.
pub trait Broker:
    Store + AdminStore + AccountStore + MapStore + HistoryStore + SecurityStore + RetentionStore
{
}

impl<S> Broker for S where
    S: Store + AdminStore + AccountStore + MapStore + HistoryStore + SecurityStore + RetentionStore
{
}

/// Teams and tokens, used by the administration commands and the configuration page.
/// A removed team is unknown to every operation except the listings.
pub trait AdminStore: Send + Sync {
    /// Creates a team.
    fn add_team(&self, team: &TeamName) -> impl Future<Output = Result<()>> + Send;

    /// Stores the hash of a new token and returns its identifier. A team has one active token:
    /// it must be revoked before another one is created.
    fn add_token(
        &self,
        team: &TeamName,
        token_hash: &[u8],
    ) -> impl Future<Output = Result<i64>> + Send;

    /// Revokes a token; false when no active token has this identifier.
    fn revoke_token(&self, id: i64) -> impl Future<Output = Result<bool>> + Send;

    /// All tokens, by identifier.
    fn tokens(&self) -> impl Future<Output = Result<Vec<TokenInfo>>> + Send;

    /// All teams, by name.
    fn teams(&self) -> impl Future<Output = Result<Vec<TeamOverview>>> + Send;

    /// Removes a team: its token is revoked and every service it owns is deleted with all that
    /// is stored for it, releasing names and aliases. The failed runs of those services are
    /// archived first and the outage history is not touched. The team's name stays reserved.
    /// The removal is entered in the audit history in the same step.
    fn remove_team(
        &self,
        team: &TeamName,
        actor: &Actor,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Gives a service to another team, which is then the only one that may write it. Fails with
    /// `Unknown("team")` for an unknown or removed team and `Unknown("service")` for an unknown
    /// service. Everything stored for the service is kept. The change is entered in the audit
    /// history in the same step.
    fn assign_service(
        &self,
        service: &ServiceName,
        team: &TeamName,
        actor: &Actor,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Revokes the active token, if any, and stores a new one, in one transaction; returns the
    /// identifier of the new token.
    fn replace_token(
        &self,
        team: &TeamName,
        token_hash: &[u8],
    ) -> impl Future<Output = Result<i64>> + Send;

    /// Name of the team that owns a token.
    fn team_of_token(&self, token_id: i64) -> impl Future<Output = Result<Option<String>>> + Send;

    /// Revokes the active token of a team; false when it had none.
    fn revoke_team_token(&self, team: &TeamName) -> impl Future<Output = Result<bool>> + Send;
}
