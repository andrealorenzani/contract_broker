// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The store traits over the key-value layout described in the parent module.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Blob, KvBackend, KvStore, decode, encode};
use crate::{
    map::{self, AffectedComponent, CallSummary, Fault, MapData, Node, RawCall},
    model::{Environment, ProviderName, Role, ServiceName, TeamName, Username, Version},
    store::{
        Access, AccountStore, ActiveClients, ActiveToken, Actor, AdminStore, Consumer, Credentials,
        DatabaseStatus, Deployment, DocumentKind, EventKind, FailedRun, FaultEvent, Finding,
        HistoryStore, MapStore, NewRun, NewSession, Publication, Result, Run, ServiceInfo,
        SessionRecord, Status, Store, StoreError, TeamOverview, TokenInfo, User, VersionInfo,
    },
};

const META: &str = "meta";
const TEAMS: &str = "teams";
const ACCOUNTS: &str = "accounts";
const NAMES: &str = "names";
const SERVICES: &str = "services";
const FAULTS: &str = "faults";

#[derive(Default, Serialize, Deserialize)]
struct Teams {
    last_token: i64,
    teams: BTreeMap<String, Team>,
}

#[derive(Default, Serialize, Deserialize)]
struct Team {
    removed: bool,
    grants: BTreeSet<String>,
    tokens: Vec<Token>,
}

#[derive(Serialize, Deserialize)]
struct Token {
    id: i64,
    hash: Vec<u8>,
    created: DateTime<Utc>,
    revoked: Option<DateTime<Utc>>,
}

impl Team {
    fn active(&self) -> Option<&Token> {
        self.tokens.iter().find(|token| token.revoked.is_none())
    }

    fn revoke_active(&mut self) -> bool {
        let mut found = false;
        for token in self.tokens.iter_mut().filter(|t| t.revoked.is_none()) {
            token.revoked = Some(Utc::now());
            found = true;
        }
        found
    }
}

impl Teams {
    /// A team that is not removed.
    fn team(&mut self, name: &TeamName) -> Result<&mut Team> {
        self.teams
            .get_mut(name.as_str())
            .filter(|team| !team.removed)
            .ok_or(StoreError::Unknown("team"))
    }

    /// Gives a team without an active token this one.
    fn issue(&mut self, name: &TeamName, hash: &[u8]) -> Result<i64> {
        let id = self.last_token + 1;
        let team = self.team(name)?;
        if team.active().is_some() {
            return Err(StoreError::Exists("active token for this team"));
        }
        team.tokens.push(Token {
            id,
            hash: hash.to_vec(),
            created: Utc::now(),
            revoked: None,
        });
        self.last_token = id;
        Ok(id)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Accounts {
    last_user: i64,
    last_session: i64,
    users: BTreeMap<String, Account>,
    sessions: Vec<Session>,
}

#[derive(Serialize, Deserialize)]
struct Account {
    id: i64,
    password_hash: String,
    role: Role,
    disabled: bool,
    must_change_password: bool,
    created: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
struct Session {
    id: i64,
    user_id: i64,
    token_hash: Vec<u8>,
    csrf_hash: Vec<u8>,
    last_seen: DateTime<Utc>,
    expires: DateTime<Utc>,
}

impl Accounts {
    fn user(&mut self, name: &Username) -> Result<&mut Account> {
        self.users
            .get_mut(name.as_str())
            .ok_or(StoreError::Unknown("user"))
    }

    fn add(&mut self, name: &Username, password_hash: &str, role: Role, must_change: bool) {
        self.last_user += 1;
        self.users.insert(
            name.to_string(),
            Account {
                id: self.last_user,
                password_hash: password_hash.to_owned(),
                role,
                disabled: false,
                must_change_password: must_change,
                created: Utc::now(),
            },
        );
    }

    /// Refuses a change that would leave no enabled administrator.
    fn keep_an_admin(&self, name: &Username) -> Result<()> {
        let others = self.users.iter().any(|(other, user)| {
            other != name.as_str() && user.role == Role::Admin && !user.disabled
        });
        let this = self
            .users
            .get(name.as_str())
            .is_some_and(|user| user.role == Role::Admin && !user.disabled);
        if this && !others {
            Err(StoreError::LastAdmin)
        } else {
            Ok(())
        }
    }

    fn end_sessions(&mut self, user_id: i64, keep: Option<i64>) {
        self.sessions
            .retain(|s| s.user_id != user_id || Some(s.id) == keep);
    }
}

#[derive(Serialize, Deserialize)]
struct Name {
    alias: Option<String>,
    created: DateTime<Utc>,
}

/// Every service with its alias: one record, so that names and aliases stay unique.
type Names = BTreeMap<String, Name>;

/// The service with this name or alias; a name wins.
fn lookup<'a>(names: &'a Names, wanted: &str) -> Option<(&'a String, &'a Name)> {
    names.get_key_value(wanted).or_else(|| {
        names
            .iter()
            .find(|(_, name)| name.alias.as_deref() == Some(wanted))
    })
}

#[derive(Default, Serialize, Deserialize)]
struct Service {
    /// In the order of their first publication.
    versions: Vec<Published>,
    deployments: BTreeMap<String, Deployed>,
}

#[derive(Serialize, Deserialize)]
struct Published {
    version: String,
    created: DateTime<Utc>,
    endpoints: Option<Blob>,
    endpoints_at: Option<DateTime<Utc>>,
    clients: Option<Blob>,
    clients_at: Option<DateTime<Utc>>,
    externals: BTreeMap<String, Blob>,
    calls: Vec<CallSummary>,
}

#[derive(Serialize, Deserialize)]
struct Deployed {
    version: String,
    at: DateTime<Utc>,
    token_id: i64,
}

impl Service {
    fn version(&self, version: &str) -> Option<&Published> {
        self.versions.iter().find(|v| v.version == version)
    }

    fn latest_clients(&self) -> Option<&Published> {
        self.versions.iter().rev().find(|v| v.clients.is_some())
    }

    /// The environments a version is deployed to.
    fn environments(&self, version: &str) -> Vec<String> {
        self.deployments
            .iter()
            .filter(|(_, deployed)| deployed.version == version)
            .map(|(environment, _)| environment.clone())
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
struct Mark {
    set_by: String,
    set_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
struct StoredRun {
    id: i64,
    service: String,
    version: String,
    environment: String,
    outcome: Status,
    created: DateTime<Utc>,
    token_id: i64,
    findings: Vec<Finding>,
}

fn runs_of(service: &str) -> String {
    format!("runs/{service}")
}

fn events_of(service: &str) -> String {
    format!("events/{service}")
}

fn calls_provider(calls: &[CallSummary], names: &[&str]) -> bool {
    calls.iter().any(|c| names.contains(&c.provider.as_str()))
}

impl<B: KvBackend> KvStore<B> {
    async fn names(&self) -> Result<Names> {
        self.read(META, NAMES).await
    }

    async fn service(&self, name: &str) -> Result<Service> {
        self.read(SERVICES, name).await
    }

    /// Creates the service if it is new, unless its name is already the alias of another one.
    async fn ensure_service(&self, service: &str) -> Result<()> {
        self.update::<Names, ()>(META, NAMES, |names| {
            if names.contains_key(service) {
                return Ok((false, ()));
            }
            if lookup(names, service).is_some() {
                return Err(StoreError::NameTaken(service.to_owned()));
            }
            names.insert(
                service.to_owned(),
                Name {
                    alias: None,
                    created: Utc::now(),
                },
            );
            Ok((true, ()))
        })
        .await
    }

    /// The names a call may use to mean this service.
    async fn names_of(&self, service: &ServiceName) -> Result<(String, Option<String>)> {
        let names = self.names().await?;
        Ok(match lookup(&names, service.as_str()) {
            Some((name, entry)) => (name.clone(), entry.alias.clone()),
            None => (service.to_string(), None),
        })
    }

    async fn document_of(&self, blob: Option<&Blob>) -> Result<Option<Value>> {
        let Some(blob) = blob else { return Ok(None) };
        match self.read_blob(blob).await? {
            Some(bytes) => Ok(Some(decode(&bytes)?)),
            None => Ok(None),
        }
    }

    /// A definition of the version picked by `pick`. A publication that replaces it meanwhile
    /// removes the old chunks, so the record is read again.
    async fn picked(
        &self,
        service: &str,
        pick: impl Fn(&Service) -> Option<&Blob> + Send,
    ) -> Result<Option<Value>> {
        for _ in 0..3 {
            let record = self.service(service).await?;
            let Some(blob) = pick(&record) else {
                return Ok(None);
            };
            if let Some(document) = self.document_of(Some(blob)).await? {
                return Ok(Some(document));
            }
        }
        Err(StoreError::Backend(format!(
            "a definition of {service} is incomplete"
        )))
    }

    async fn active_clients(
        &self,
        service: &str,
        providers: Option<&[&str]>,
    ) -> Result<Vec<ActiveClients>> {
        let record = self.service(service).await?;
        let latest = record.latest_clients().map(|v| v.version.clone());
        let mut active = Vec::new();
        for version in record.versions.iter().rev() {
            let environments = record.environments(&version.version);
            let latest = latest.as_deref() == Some(&version.version);
            if (!latest && environments.is_empty())
                || providers.is_some_and(|names| !calls_provider(&version.calls, names))
            {
                continue;
            }
            if let Some(definition) = self.document_of(version.clients.as_ref()).await? {
                active.push(ActiveClients {
                    service: service.to_owned(),
                    version: version.version.clone(),
                    latest,
                    environments,
                    definition,
                });
            }
        }
        Ok(active)
    }

    async fn known(&self, service: &ServiceName) -> Result<()> {
        if self.names().await?.contains_key(service.as_str()) {
            Ok(())
        } else {
            Err(StoreError::Unknown("service"))
        }
    }

    async fn add_event(&self, event: &FaultEvent) -> Result<()> {
        self.write(&events_of(&event.service), &event.id, event)
            .await
    }

    async fn mark(&self, service: &ServiceName, actor: &Actor, event: FaultEvent) -> Result<()> {
        self.known(service).await?;
        // The history first: a failure in between leaves an entry, never a silent change.
        self.add_event(&event).await?;
        let mark = Mark {
            set_by: actor.to_string(),
            set_at: event.at,
        };
        self.write(FAULTS, service.as_str(), &mark).await
    }

    /// The services whose history is asked for.
    async fn history_of(&self, service: Option<&ServiceName>) -> Result<Vec<String>> {
        Ok(match service {
            Some(service) => vec![service.to_string()],
            None => self.names().await?.into_keys().collect(),
        })
    }

    async fn teams_record(&self) -> Result<Teams> {
        self.read(META, TEAMS).await
    }

    async fn change_teams<R: Send>(
        &self,
        change: impl FnMut(&mut Teams) -> Result<(bool, R)> + Send,
    ) -> Result<R> {
        self.update(META, TEAMS, change).await
    }

    async fn accounts(&self) -> Result<Accounts> {
        self.read(META, ACCOUNTS).await
    }

    async fn change_accounts<R: Send>(
        &self,
        change: impl FnMut(&mut Accounts) -> Result<(bool, R)> + Send,
    ) -> Result<R> {
        self.update(META, ACCOUNTS, change).await
    }

    async fn stored_runs(&self, service: &str) -> Result<Vec<StoredRun>> {
        Ok(self
            .all::<StoredRun>(&runs_of(service))
            .await?
            .into_iter()
            .map(|(_, run)| run)
            .collect())
    }
}

impl<B: KvBackend> Store for KvStore<B> {
    fn database_status(&self) -> DatabaseStatus {
        DatabaseStatus::Connected(self.info.clone())
    }

    async fn access(&self, token_hash: &[u8], service: &str) -> Result<Option<Access>> {
        let record = self.teams_record().await?;
        Ok(record.teams.values().find_map(|team| {
            let token = team.tokens.iter().find(|t| t.hash == token_hash)?;
            Some(Access {
                token_id: token.id,
                revoked: token.revoked.is_some(),
                granted: team.grants.contains(service),
            })
        }))
    }

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        self.ensure_service(service.as_str()).await?;
        // Written first; the compare-and-set of the service record makes it visible.
        let blob = self.write_blob(&encode(document)?).await?;
        let calls = match publication {
            Publication::Clients => map::summarize(document),
            _ => Vec::new(),
        };
        let replaced = self
            .update::<Service, Option<Blob>>(SERVICES, service.as_str(), |record| {
                let now = Utc::now();
                let position = record
                    .versions
                    .iter()
                    .position(|v| v.version == version.as_str());
                let position = position.unwrap_or_else(|| {
                    record.versions.push(Published {
                        version: version.to_string(),
                        created: now,
                        endpoints: None,
                        endpoints_at: None,
                        clients: None,
                        clients_at: None,
                        externals: BTreeMap::new(),
                        calls: Vec::new(),
                    });
                    record.versions.len() - 1
                });
                let target = &mut record.versions[position];
                let old = match publication {
                    Publication::Endpoints => {
                        target.endpoints_at = Some(now);
                        target.endpoints.replace(blob.clone())
                    }
                    Publication::Clients => {
                        target.clients_at = Some(now);
                        target.calls.clone_from(&calls);
                        target.clients.replace(blob.clone())
                    }
                    Publication::External(provider) => {
                        target.externals.insert(provider.to_string(), blob.clone())
                    }
                };
                Ok((true, old))
            })
            .await?;
        if let Some(old) = replaced {
            self.delete_blob(&old).await?;
        }
        // The log is written after the commit: a crash in between loses a log line only.
        let entry = serde_json::json!({
            "version": version, "kind": format!("{publication:?}"), "token_id": token_id,
            "at": Utc::now(),
        });
        self.write(
            &format!("publications/{service}"),
            &uuid::Uuid::now_v7().to_string(),
            &entry,
        )
        .await
    }

    async fn deploy(
        &self,
        service: &ServiceName,
        environment: &Environment,
        version: &Version,
        token_id: i64,
    ) -> Result<()> {
        self.update::<Service, ()>(SERVICES, service.as_str(), |record| {
            if record.version(version.as_str()).is_none() {
                return Err(StoreError::Unknown("version"));
            }
            record.deployments.insert(
                environment.to_string(),
                Deployed {
                    version: version.to_string(),
                    at: Utc::now(),
                    token_id,
                },
            );
            Ok((true, ()))
        })
        .await
    }

    async fn services(&self) -> Result<Vec<ServiceInfo>> {
        Ok(self
            .names()
            .await?
            .into_iter()
            .map(|(name, entry)| ServiceInfo {
                name,
                created_at: entry.created,
            })
            .collect())
    }

    async fn service_exists(&self, service: &ServiceName) -> Result<bool> {
        Ok(self.names().await?.contains_key(service.as_str()))
    }

    async fn versions(&self, service: &ServiceName) -> Result<Vec<VersionInfo>> {
        Ok(self
            .service(service.as_str())
            .await?
            .versions
            .into_iter()
            .rev()
            .map(|v| VersionInfo {
                version: v.version,
                created_at: v.created,
                endpoints_published_at: v.endpoints_at,
                clients_published_at: v.clients_at,
            })
            .collect())
    }

    async fn document(
        &self,
        service: &ServiceName,
        version: &str,
        kind: DocumentKind,
    ) -> Result<Option<Value>> {
        self.picked(service.as_str(), |record| {
            let found = record.version(version)?;
            match kind {
                DocumentKind::Endpoints => found.endpoints.as_ref(),
                DocumentKind::Clients => found.clients.as_ref(),
            }
        })
        .await
    }

    async fn external(
        &self,
        service: &ServiceName,
        version: &Version,
        provider: &ProviderName,
    ) -> Result<Option<Value>> {
        self.picked(service.as_str(), |record| {
            record
                .version(version.as_str())?
                .externals
                .get(provider.as_str())
        })
        .await
    }

    async fn deployments(&self, service: &ServiceName) -> Result<Vec<Deployment>> {
        Ok(self
            .service(service.as_str())
            .await?
            .deployments
            .into_iter()
            .map(|(environment, deployed)| Deployment {
                environment,
                version: deployed.version,
                deployed_at: deployed.at,
            })
            .collect())
    }

    async fn deployed_version(
        &self,
        service: &ServiceName,
        environment: &Environment,
    ) -> Result<Option<String>> {
        let mut record = self.service(service.as_str()).await?;
        Ok(record
            .deployments
            .remove(environment.as_str())
            .map(|deployed| deployed.version))
    }

    async fn latest_endpoints_version(&self, service: &ServiceName) -> Result<Option<String>> {
        Ok(self
            .service(service.as_str())
            .await?
            .versions
            .into_iter()
            .rev()
            .find(|v| v.endpoints.is_some())
            .map(|v| v.version))
    }

    async fn consumers(
        &self,
        provider: &ServiceName,
        environment: &Environment,
    ) -> Result<Vec<Consumer>> {
        let (name, alias) = self.names_of(provider).await?;
        let mut wanted = vec![name.as_str()];
        wanted.extend(alias.as_deref());
        let mut consumers = Vec::new();
        for service in self.names().await?.into_keys() {
            let record = self.service(&service).await?;
            let deployed = record.deployments.get(environment.as_str());
            let chosen = match deployed {
                Some(deployed) => record.version(&deployed.version),
                None => record.latest_clients(),
            };
            let Some(chosen) = chosen.filter(|v| calls_provider(&v.calls, &wanted)) else {
                continue;
            };
            if let Some(definition) = self.document_of(chosen.clients.as_ref()).await? {
                consumers.push(Consumer {
                    version: chosen.version.clone(),
                    deployed: deployed.is_some(),
                    definition,
                    service,
                });
            }
        }
        Ok(consumers)
    }

    async fn clients_of(&self, service: &ServiceName) -> Result<Vec<ActiveClients>> {
        self.active_clients(service.as_str(), None).await
    }

    async fn callers_of(&self, provider: &ServiceName) -> Result<Vec<ActiveClients>> {
        let (name, alias) = self.names_of(provider).await?;
        let mut wanted = vec![name.as_str()];
        wanted.extend(alias.as_deref());
        let mut active = Vec::new();
        for service in self.names().await?.into_keys() {
            active.extend(self.active_clients(&service, Some(&wanted)).await?);
        }
        Ok(active)
    }

    async fn add_run(
        &self,
        service: &ServiceName,
        version: &Version,
        run: &NewRun,
        token_id: i64,
    ) -> Result<i64> {
        self.ensure_service(service.as_str()).await?;
        let id = self
            .update::<i64, i64>(META, "run_seq", |last| {
                *last += 1;
                Ok((true, *last))
            })
            .await?;
        let stored = StoredRun {
            id,
            service: service.to_string(),
            version: version.to_string(),
            environment: run.environment.to_string(),
            outcome: run.outcome,
            created: Utc::now(),
            token_id,
            findings: run.findings.clone(),
        };
        self.write(&runs_of(service.as_str()), &format!("{id:020}"), &stored)
            .await?;
        Ok(id)
    }

    async fn runs(&self, service: &ServiceName, limit: i64) -> Result<Vec<Run>> {
        let mut runs = self.stored_runs(service.as_str()).await?;
        runs.sort_by_key(|run| std::cmp::Reverse(run.id));
        runs.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(runs
            .into_iter()
            .map(|run| Run {
                id: run.id,
                version: run.version,
                environment: run.environment,
                outcome: run.outcome,
                created_at: run.created,
                findings: run.findings,
            })
            .collect())
    }
}

impl<B: KvBackend> AdminStore for KvStore<B> {
    async fn add_team(&self, team: &TeamName) -> Result<()> {
        self.change_teams(|record| {
            if record.teams.contains_key(team.as_str()) {
                return Err(StoreError::Exists("team"));
            }
            record.teams.insert(team.to_string(), Team::default());
            Ok((true, ()))
        })
        .await
    }

    async fn grant(&self, team: &TeamName, service: &ServiceName) -> Result<()> {
        self.change_teams(|record| {
            let added = record.team(team)?.grants.insert(service.to_string());
            Ok((added, ()))
        })
        .await
    }

    async fn remove_grant(&self, team: &TeamName, service: &ServiceName) -> Result<bool> {
        self.change_teams(|record| {
            let removed = record.team(team)?.grants.remove(service.as_str());
            Ok((removed, removed))
        })
        .await
    }

    async fn add_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        self.change_teams(|record| Ok((true, record.issue(team, token_hash)?)))
            .await
    }

    async fn revoke_token(&self, id: i64) -> Result<bool> {
        self.change_teams(|record| {
            let found = record
                .teams
                .values_mut()
                .flat_map(|team| team.tokens.iter_mut())
                .find(|token| token.id == id && token.revoked.is_none());
            let revoked = found.is_some();
            if let Some(token) = found {
                token.revoked = Some(Utc::now());
            }
            Ok((revoked, revoked))
        })
        .await
    }

    async fn tokens(&self) -> Result<Vec<TokenInfo>> {
        let record = self.teams_record().await?;
        let mut tokens: Vec<TokenInfo> = record
            .teams
            .iter()
            .flat_map(|(name, team)| {
                team.tokens.iter().map(|token| TokenInfo {
                    id: token.id,
                    team: name.clone(),
                    created_at: token.created,
                    revoked_at: token.revoked,
                })
            })
            .collect();
        tokens.sort_by_key(|token| token.id);
        Ok(tokens)
    }

    async fn teams(&self) -> Result<Vec<TeamOverview>> {
        Ok(self
            .teams_record()
            .await?
            .teams
            .into_iter()
            .map(|(name, team)| TeamOverview {
                name,
                removed: team.removed,
                token: team.active().map(|token| ActiveToken {
                    id: token.id,
                    created_at: token.created,
                }),
                services: team.grants.into_iter().collect(),
            })
            .collect())
    }

    async fn remove_team(&self, team: &TeamName) -> Result<()> {
        self.change_teams(|record| {
            let team = record.team(team)?;
            team.revoke_active();
            team.grants.clear();
            team.removed = true;
            Ok((true, ()))
        })
        .await
    }

    async fn replace_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        self.change_teams(|record| {
            record.team(team)?.revoke_active();
            Ok((true, record.issue(team, token_hash)?))
        })
        .await
    }

    async fn team_of_token(&self, token_id: i64) -> Result<Option<String>> {
        Ok(self
            .teams_record()
            .await?
            .teams
            .into_iter()
            .find(|(_, team)| team.tokens.iter().any(|t| t.id == token_id))
            .map(|(name, _)| name))
    }

    async fn revoke_team_token(&self, team: &TeamName) -> Result<bool> {
        self.change_teams(|record| {
            let revoked = record.team(team)?.revoke_active();
            Ok((revoked, revoked))
        })
        .await
    }
}

impl<B: KvBackend> AccountStore for KvStore<B> {
    async fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<()> {
        self.change_accounts(|record| {
            if record.users.contains_key(username.as_str()) {
                return Err(StoreError::Exists("account"));
            }
            record.add(username, password_hash, role, false);
            Ok((true, ()))
        })
        .await
    }

    async fn credentials(&self, username: &Username) -> Result<Option<Credentials>> {
        let mut record = self.accounts().await?;
        Ok(record
            .users
            .remove(username.as_str())
            .map(|user| Credentials {
                user_id: user.id,
                password_hash: user.password_hash,
                role: user.role,
                disabled: user.disabled,
                must_change_password: user.must_change_password,
            }))
    }

    async fn users(&self) -> Result<Vec<User>> {
        Ok(self
            .accounts()
            .await?
            .users
            .into_iter()
            .map(|(username, user)| User {
                username,
                role: user.role,
                disabled: user.disabled,
                must_change_password: user.must_change_password,
                created_at: user.created,
            })
            .collect())
    }

    async fn set_role(&self, username: &Username, role: Role) -> Result<()> {
        self.change_accounts(|record| {
            record.user(username)?;
            if role != Role::Admin {
                record.keep_an_admin(username)?;
            }
            record.user(username)?.role = role;
            Ok((true, ()))
        })
        .await
    }

    async fn set_disabled(&self, username: &Username, disabled: bool) -> Result<()> {
        self.change_accounts(|record| {
            record.user(username)?;
            if disabled {
                record.keep_an_admin(username)?;
            }
            let user = record.user(username)?;
            user.disabled = disabled;
            let id = user.id;
            if disabled {
                record.end_sessions(id, None);
            }
            Ok((true, ()))
        })
        .await
    }

    async fn set_temporary_password(&self, username: &Username, password_hash: &str) -> Result<()> {
        self.change_accounts(|record| {
            let user = record.user(username)?;
            password_hash.clone_into(&mut user.password_hash);
            user.must_change_password = true;
            let id = user.id;
            record.end_sessions(id, None);
            Ok((true, ()))
        })
        .await
    }

    async fn change_password(
        &self,
        user_id: i64,
        session_id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> Result<bool> {
        self.change_accounts(|record| {
            let user = record.users.values_mut().find(|user| {
                user.id == user_id && user.password_hash == old_hash && !user.disabled
            });
            let Some(user) = user else {
                return Ok((false, false));
            };
            new_hash.clone_into(&mut user.password_hash);
            user.must_change_password = false;
            record.end_sessions(user_id, Some(session_id));
            Ok((true, true))
        })
        .await
    }

    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        let lifetime = chrono::Duration::from_std(session.lifetime)
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        self.change_accounts(|record| {
            let current = record.users.values().any(|user| {
                user.id == session.user_id
                    && user.password_hash == session.password_hash
                    && !user.disabled
            });
            if !current {
                return Ok((false, false));
            }
            if let Some(replaced) = session.replaces {
                record.sessions.retain(|s| s.token_hash != replaced);
            }
            record.last_session += 1;
            let now = Utc::now();
            record.sessions.push(Session {
                id: record.last_session,
                user_id: session.user_id,
                token_hash: session.token_hash.to_vec(),
                csrf_hash: session.csrf_hash.to_vec(),
                last_seen: now,
                expires: now + lifetime,
            });
            Ok((true, true))
        })
        .await
    }

    async fn session(&self, token_hash: &[u8]) -> Result<Option<SessionRecord>> {
        let record = self.accounts().await?;
        Ok(record
            .sessions
            .iter()
            .find(|s| s.token_hash == token_hash)
            .and_then(|s| {
                let (name, user) = record.users.iter().find(|(_, u)| u.id == s.user_id)?;
                Some(SessionRecord {
                    id: s.id,
                    user_id: s.user_id,
                    username: name.clone(),
                    role: user.role,
                    disabled: user.disabled,
                    must_change_password: user.must_change_password,
                    csrf_hash: s.csrf_hash.clone(),
                    last_seen_at: s.last_seen,
                    expires_at: s.expires,
                    now: Utc::now(),
                })
            }))
    }

    async fn touch_session(&self, id: i64) -> Result<()> {
        self.change_accounts(|record| {
            let found = record.sessions.iter_mut().find(|s| s.id == id);
            let changed = found.is_some();
            if let Some(session) = found {
                session.last_seen = Utc::now();
            }
            Ok((changed, ()))
        })
        .await
    }

    async fn delete_session(&self, id: i64) -> Result<()> {
        self.change_accounts(|record| {
            let before = record.sessions.len();
            record.sessions.retain(|s| s.id != id);
            Ok((record.sessions.len() != before, ()))
        })
        .await
    }

    async fn purge_sessions(&self, idle: Duration) -> Result<()> {
        let idle = chrono::Duration::from_std(idle)
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        self.change_accounts(|record| {
            let now = Utc::now();
            let before = record.sessions.len();
            record
                .sessions
                .retain(|s| s.expires > now && s.last_seen > now - idle);
            Ok((record.sessions.len() != before, ()))
        })
        .await
    }

    async fn bootstrap_admin(&self, username: &Username, password_hash: &str) -> Result<bool> {
        self.change_accounts(|record| {
            let taken = record.users.contains_key(username.as_str())
                || record.users.values().any(|user| user.role == Role::Admin);
            if !taken {
                record.add(username, password_hash, Role::Admin, true);
            }
            Ok((!taken, !taken))
        })
        .await
    }
}

impl<B: KvBackend> MapStore for KvStore<B> {
    async fn set_alias(&self, service: &ServiceName, alias: Option<&ServiceName>) -> Result<()> {
        self.update::<Names, ()>(META, NAMES, |names| {
            if let Some(alias) = alias {
                let taken = names.iter().any(|(name, entry)| {
                    name != service.as_str()
                        && (name == alias.as_str()
                            || entry.alias.as_deref() == Some(alias.as_str()))
                });
                if taken {
                    return Err(StoreError::NameTaken(alias.to_string()));
                }
                if !names.contains_key(service.as_str()) {
                    if lookup(names, service.as_str()).is_some() {
                        return Err(StoreError::NameTaken(service.to_string()));
                    }
                    names.insert(
                        service.to_string(),
                        Name {
                            alias: None,
                            created: Utc::now(),
                        },
                    );
                }
            }
            match names.get_mut(service.as_str()) {
                Some(entry) => {
                    entry.alias = alias.map(ServiceName::to_string);
                    Ok((true, ()))
                }
                None => Ok((false, ())),
            }
        })
        .await
    }

    async fn resolve_name(&self, name: &ServiceName) -> Result<Option<ServiceName>> {
        let names = self.names().await?;
        Ok(lookup(&names, name.as_str())
            .and_then(|(found, _)| ServiceName::new(found.as_str()).ok()))
    }

    async fn map_data(&self) -> Result<MapData> {
        let names = self.names().await?;
        let mut calls = Vec::new();
        for service in names.keys() {
            let record = self.service(service).await?;
            let latest = record.latest_clients().map(|v| v.calls.clone());
            calls.extend(
                latest
                    .into_iter()
                    .flatten()
                    .map(|summary| RawCall::new(service.clone(), summary)),
            );
        }
        Ok(MapData {
            services: names
                .into_iter()
                .map(|(name, entry)| Node {
                    name,
                    alias: entry.alias,
                })
                .collect(),
            calls,
            faults: self.faults().await?,
        })
    }

    async fn faults(&self) -> Result<Vec<Fault>> {
        let mut faults: Vec<Fault> = self
            .all::<Mark>(FAULTS)
            .await?
            .into_iter()
            .map(|(service, mark)| Fault {
                service,
                set_by: mark.set_by,
                set_at: mark.set_at,
            })
            .collect();
        faults.sort_by(|a, b| a.service.cmp(&b.service));
        Ok(faults)
    }

    async fn set_fault(&self, service: &ServiceName, actor: &Actor) -> Result<()> {
        let event = FaultEvent::new(service.as_str(), EventKind::Set, actor, None);
        self.mark(service, actor, event).await
    }

    async fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> Result<()> {
        let affected = Some(affected.to_vec());
        let event = FaultEvent::new(service.as_str(), EventKind::Outage, actor, affected);
        self.mark(service, actor, event).await
    }

    async fn clear_fault(&self, service: &ServiceName, actor: &Actor) -> Result<bool> {
        self.known(service).await?;
        if self.find::<Mark>(FAULTS, service.as_str()).await?.is_none() {
            return Ok(false);
        }
        let event = FaultEvent::new(service.as_str(), EventKind::Clear, actor, None);
        self.add_event(&event).await?;
        self.backend.delete(FAULTS, service.as_str()).await?;
        Ok(true)
    }
}

impl<B: KvBackend> HistoryStore for KvStore<B> {
    async fn fault_events(
        &self,
        service: Option<&ServiceName>,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<FaultEvent>> {
        let mut events = Vec::new();
        for name in self.history_of(service).await? {
            events.extend(
                self.all::<FaultEvent>(&events_of(&name))
                    .await?
                    .into_iter()
                    .map(|(_, event)| event)
                    .filter(|event| before.is_none_or(|before| event.id.as_str() < before)),
            );
        }
        events.sort_by(|a, b| b.id.cmp(&a.id));
        events.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(events)
    }

    async fn failed_runs(
        &self,
        service: Option<&ServiceName>,
        before: Option<i64>,
        limit: i64,
    ) -> Result<Vec<FailedRun>> {
        let mut runs = Vec::new();
        for name in self.history_of(service).await? {
            runs.extend(
                self.stored_runs(&name)
                    .await?
                    .into_iter()
                    .filter(|run| run.outcome == Status::Fail)
                    .filter(|run| before.is_none_or(|before| run.id < before)),
            );
        }
        runs.sort_by_key(|run| std::cmp::Reverse(run.id));
        runs.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(runs
            .into_iter()
            .map(|run| FailedRun {
                id: run.id,
                service: run.service,
                version: run.version,
                environment: run.environment,
                created_at: run.created,
                findings: run
                    .findings
                    .into_iter()
                    .filter(|finding| finding.status == Status::Fail)
                    .collect(),
            })
            .collect())
    }
}
