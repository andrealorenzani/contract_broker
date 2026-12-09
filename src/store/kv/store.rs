// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The store traits over the key-value layout described in the parent module.

// The traits, one file each; the records and the shared methods stay here.
mod account;
mod admin;
mod contracts;
mod history;
mod interactions;

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    ATTEMPTS, Action, Blob, Changes, KvBackend, KvStore, Op, decode, encode,
    retention::{PAIRS, PAIRS_IN_STEP, Pairs, by_provider},
};
use crate::{
    definitions,
    map::{self, AffectedComponent, CallSummary, Fault, MapData, Node, RawCall},
    model::{
        Environment, FaultDetails, ProviderName, Role, ServiceName, Severity, TeamName, Username,
        Version,
    },
    store::{
        Access, AccountStore, ActiveClients, ActiveToken, Actor, AdminStore, AuditEvent, AuditKind,
        BadgePair, Consumer, Credentials, DatabaseStatus, Deployment, DocumentKind, EventKind,
        FailedRun, FaultEvent, Finding, HistoryStore, MapStore, NewRun, NewSession, Publication,
        Registration, Result, Run, ServiceInfo, SessionRecord, Status, Store, StoreError,
        TeamOverview, TokenInfo, User, VersionInfo, Writing,
    },
    verification,
};

pub(super) const META: &str = "meta";
const TEAMS: &str = "teams";
const ACCOUNTS: &str = "accounts";
const NAMES: &str = "names";
pub(super) const SERVICES: &str = "services";
const FAULTS: &str = "faults";
/// Names of removed services, whose histories are still read.
pub(super) const ARCHIVED: &str = "archived";

#[derive(Default, Serialize, Deserialize)]
struct Teams {
    last_token: i64,
    teams: BTreeMap<String, Team>,
}

#[derive(Default, Serialize, Deserialize)]
struct Team {
    removed: bool,
    /// Grants of releases before 0.4.0, read once at start-up to give services their team.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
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

#[derive(Clone, Serialize, Deserialize)]
struct Name {
    alias: Option<String>,
    /// The team that owns the service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    created: DateTime<Utc>,
    /// The service is being removed: readers do not see it.
    #[serde(default)]
    removing: bool,
}

/// Every service with its alias: one record, so that names and aliases stay unique.
type Names = BTreeMap<String, Name>;

/// Refuses an alias that is the name or the alias of another service.
fn check_alias(names: &Names, service: &ServiceName, alias: &ServiceName) -> Result<()> {
    let taken = names.iter().any(|(name, entry)| {
        name != service.as_str()
            && (name == alias.as_str() || entry.alias.as_deref() == Some(alias.as_str()))
    });
    if taken {
        Err(StoreError::NameTaken(alias.to_string()))
    } else {
        Ok(())
    }
}

/// The service with this name or alias; a name wins.
fn lookup<'a>(names: &'a Names, wanted: &str) -> Option<(&'a String, &'a Name)> {
    names.get_key_value(wanted).or_else(|| {
        names
            .iter()
            .find(|(_, name)| name.alias.as_deref() == Some(wanted))
    })
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Service {
    /// In the order of their first publication.
    pub(super) versions: Vec<Published>,
    deployments: BTreeMap<String, Deployed>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Published {
    version: String,
    created: DateTime<Utc>,
    pub(super) endpoints: Option<Blob>,
    endpoints_at: Option<DateTime<Utc>>,
    pub(super) clients: Option<Blob>,
    clients_at: Option<DateTime<Utc>>,
    pub(super) externals: BTreeMap<String, Blob>,
    calls: Vec<CallSummary>,
    /// The digests of the definitions; absent for what was published before they were kept.
    #[serde(default)]
    endpoints_sha256: Option<String>,
    #[serde(default)]
    clients_sha256: Option<String>,
    #[serde(default)]
    external_sha256: BTreeMap<String, String>,
}

impl Published {
    /// The definition a publication would replace, with its digest when it has one.
    fn previous(&self, publication: &Publication) -> (Option<&Blob>, Option<&String>) {
        match publication {
            Publication::Endpoints => (self.endpoints.as_ref(), self.endpoints_sha256.as_ref()),
            Publication::Clients => (self.clients.as_ref(), self.clients_sha256.as_ref()),
            Publication::External(provider) => (
                self.externals.get(provider.as_str()),
                self.external_sha256.get(provider.as_str()),
            ),
        }
    }

    fn set_digest(&mut self, publication: &Publication, digest: &str) {
        let digest = digest.to_owned();
        match publication {
            Publication::Endpoints => self.endpoints_sha256 = Some(digest),
            Publication::Clients => self.clients_sha256 = Some(digest),
            Publication::External(provider) => {
                self.external_sha256.insert(provider.to_string(), digest);
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Deployed {
    version: String,
    at: DateTime<Utc>,
    token_id: i64,
}

impl Teams {
    /// The team of an active token.
    fn writer(&self, token_id: i64) -> Result<&str> {
        self.teams
            .iter()
            .find(|(_, team)| {
                !team.removed && team.active().is_some_and(|token| token.id == token_id)
            })
            .map(|(name, _)| name.as_str())
            .ok_or(StoreError::Unknown("token"))
    }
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
    // Marks written before 1.1.0 have neither: empty and `HIGH`.
    #[serde(default)]
    description: String,
    #[serde(default)]
    severity: Severity,
}

#[derive(Serialize, Deserialize)]
pub(super) struct StoredRun {
    pub(super) id: i64,
    service: String,
    version: String,
    environment: String,
    pub(super) outcome: Status,
    pub(super) created: DateTime<Utc>,
    token_id: i64,
    pub(super) findings: Vec<Finding>,
    /// The owner at the removal, kept with an archived run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    team: Option<String>,
}

pub(super) fn runs_of(service: &str) -> String {
    format!("runs/{service}")
}

pub(super) fn archive_of(service: &str) -> String {
    format!("archive/{service}")
}

pub(super) fn events_of(service: &str) -> String {
    format!("events/{service}")
}

fn calls_provider(calls: &[CallSummary], names: &[&str]) -> bool {
    calls.iter().any(|c| names.contains(&c.provider.as_str()))
}

impl<B: KvBackend> KvStore<B> {
    /// The services that readers see.
    async fn names(&self) -> Result<Names> {
        let mut names: Names = self.read(META, NAMES).await?;
        names.retain(|_, entry| !entry.removing);
        Ok(names)
    }

    /// Every service name, those being removed included.
    pub(super) async fn all_names(&self) -> Result<std::collections::BTreeSet<String>> {
        Ok(self.read::<Names>(META, NAMES).await?.into_keys().collect())
    }

    /// Checks that a write may be made: the service is in the broker and, with a token, the
    /// token is active and its team owns the service. Returns the conditions under which
    /// that still holds: every write is made in one transaction with them.
    async fn permit(&self, service: &str, token_id: Option<i64>) -> Result<Vec<Op>> {
        let mut conditions = Vec::new();
        let team = match token_id {
            Some(id) => {
                let teams = self.latest::<Teams>(META, TEAMS).await?;
                let team = teams.value.writer(id)?.to_owned();
                conditions.extend(teams.unchanged());
                Some(team)
            }
            None => None,
        };
        let names = self.latest::<Names>(META, NAMES).await?;
        let listed = names
            .value
            .get(service)
            .filter(|entry| !entry.removing)
            .ok_or(StoreError::Unknown("service"))?;
        if team.is_some() && listed.team != team {
            return Err(StoreError::NotOwner);
        }
        conditions.extend(names.unchanged());
        Ok(conditions)
    }

    /// Changes the record of a service, in one step with the check of the owner.
    async fn write_service<R: Send>(
        &self,
        service: &str,
        token_id: Option<i64>,
        mut change: impl FnMut(&mut Service) -> Result<R> + Send,
    ) -> Result<R> {
        self.write_service_audited(service, token_id, move |record| {
            change(record).map(|result| (result, None))
        })
        .await
    }

    /// As [`Self::write_service`], with the audit entry of the change in the same step.
    async fn write_service_audited<R: Send>(
        &self,
        service: &str,
        token_id: Option<i64>,
        mut change: impl FnMut(&mut Service) -> Result<(R, Option<AuditEvent>)> + Send,
    ) -> Result<R> {
        for attempt in 0..ATTEMPTS {
            let ops = self.permit(service, token_id).await?;
            let mut record = self.latest::<Service>(SERVICES, service).await?;
            let (result, event) = change(&mut record.value)?;
            let mut changes = Changes {
                ops,
                ..Changes::default()
            };
            self.replacing(&mut changes, &record).await?;
            if let Some(event) = &event {
                self.audit_step(&mut changes, event).await?;
            }
            if self.apply(changes).await? {
                return Ok(result);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    /// Creates the service, with no team, when its name is new.
    async fn ensure_name(&self, service: &ServiceName) -> Result<()> {
        self.update::<Names, ()>(META, NAMES, |names| {
            if let Some(entry) = names.get(service.as_str()) {
                return if entry.removing {
                    Err(StoreError::Unknown("service"))
                } else {
                    Ok((false, ()))
                };
            }
            if lookup(names, service.as_str()).is_some() {
                return Err(StoreError::NameTaken(service.to_string()));
            }
            let entry = Name {
                alias: None,
                team: None,
                created: Utc::now(),
                removing: false,
            };
            names.insert(service.to_string(), entry);
            Ok((true, ()))
        })
        .await
    }

    /// One publication, whoever makes it.
    async fn store_definition(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        writer: Writing<'_>,
    ) -> Result<()> {
        let token_id = match writer {
            Writing::Token(id) => Some(id),
            Writing::Account(_) => None,
        };
        // Refused before anything is written, and again when the record is replaced.
        self.permit(service.as_str(), token_id).await?;
        let digest = definitions::digest(document);
        // The digest of a definition stored before digests were kept, read once.
        let mut undigested = None;
        let record = self.service(service.as_str()).await?;
        if let Some(published) = record.version(version.as_str()) {
            match published.previous(publication) {
                (_, Some(old)) if *old == digest => return Ok(()),
                (Some(blob), None) => {
                    if let Some(bytes) = self.read_blob(blob).await? {
                        let stored: Value = serde_json::from_slice(&bytes)
                            .map_err(|error| StoreError::Backend(error.to_string()))?;
                        undigested = Some(definitions::digest(&stored));
                    }
                    if undigested.as_ref() == Some(&digest) {
                        // It gets its digest now, and nothing else changes.
                        return self
                            .write_service(service.as_str(), token_id, |record| {
                                if let Some(found) = record
                                    .versions
                                    .iter_mut()
                                    .find(|v| v.version == version.as_str())
                                {
                                    found.set_digest(publication, &digest);
                                }
                                Ok(())
                            })
                            .await;
                    }
                }
                _ => {}
            }
        }
        let actor = match writer {
            Writing::Token(id) => {
                let team = self.teams_record().await?.writer(id)?.to_owned();
                Actor::Team(team, id)
            }
            Writing::Account(username) => Actor::Account(username.to_owned()),
        };
        // Written first; the compare-and-set of the service record makes it visible.
        let blob = self.write_blob(&encode(document)?).await?;
        let calls = match publication {
            Publication::Clients => map::summarize(document),
            _ => Vec::new(),
        };
        let replaced = self
            .write_service_audited(service.as_str(), token_id, |record| {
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
                        endpoints_sha256: None,
                        clients_sha256: None,
                        external_sha256: BTreeMap::new(),
                    });
                    record.versions.len() - 1
                });
                let target = &mut record.versions[position];
                let (stored, known) = target.previous(publication);
                let before = stored.and_then(|_| known.or(undigested.as_ref()).cloned());
                // Another publication of the same definition may have come in between.
                if before.as_ref() == Some(&digest) {
                    return Ok(((Some(blob.clone()), false), None));
                }
                let event = before.map(|before| {
                    AuditEvent::replaced(
                        &actor,
                        service.as_str(),
                        version.as_str(),
                        &publication.words(),
                        &before,
                        &digest,
                    )
                });
                target.set_digest(publication, &digest);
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
                Ok(((old, true), event))
            })
            .await;
        let (replaced, changed) = match replaced {
            Ok(replaced) => replaced,
            Err(refused) => {
                self.delete_blob(&blob).await?;
                return Err(refused);
            }
        };
        if let Some(old) = replaced {
            self.delete_blob(&old).await?;
        }
        if !changed {
            return Ok(());
        }
        // The log is written after the commit: a crash in between loses a log line only.
        let account = match writer {
            Writing::Token(_) => None,
            Writing::Account(username) => Some(username),
        };
        let entry = serde_json::json!({
            "version": version, "kind": format!("{publication:?}"), "token_id": token_id,
            "account": account, "at": Utc::now(),
        });
        self.write(
            &format!("publications/{service}"),
            &uuid::Uuid::now_v7().to_string(),
            &entry,
        )
        .await
    }

    async fn service(&self, name: &str) -> Result<Service> {
        self.read(SERVICES, name).await
    }

    /// Finishes the removal of every service marked for it: those of a team being removed,
    /// and those a crash left. Safe to run again.
    pub(super) async fn sweep(&self) -> Result<()> {
        let names: Names = self.read(META, NAMES).await?;
        for (name, listed) in names {
            if listed.removing {
                self.remove_service(&name).await?;
            }
        }
        Ok(())
    }

    /// Applies the steps only while the service is still marked for removal: once another
    /// sweep released the name, a new service of that name is not touched. False when the
    /// service is not marked any more.
    async fn while_removing(&self, service: &str, ops: &[Op]) -> Result<bool> {
        for attempt in 0..ATTEMPTS {
            let names = self.latest::<Names>(META, NAMES).await?;
            if !names.value.get(service).is_some_and(|e| e.removing) {
                return Ok(false);
            }
            let mut all: Vec<Op> = names.unchanged().into_iter().collect();
            all.extend_from_slice(ops);
            if self.backend.transact(all).await? {
                return Ok(true);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    /// Deletes everything stored for a service that is marked for removal. No write can
    /// reach it: each one requires an unmarked name. Each step can be repeated; the name is
    /// released last.
    async fn remove_service(&self, service: &str) -> Result<()> {
        let names: Names = self.read(META, NAMES).await?;
        let Some(listed) = names.get(service).filter(|e| e.removing) else {
            return Ok(());
        };
        let team = listed.team.clone().unwrap_or_default();
        let runs = runs_of(service);
        for (key, mut run) in self.all::<StoredRun>(&runs).await? {
            self.forget_pairs(&run).await?;
            if run.outcome == Status::Fail {
                run.team.get_or_insert_with(|| team.clone());
                run.findings
                    .retain(|finding| finding.status == Status::Fail);
                self.write(&archive_of(service), &key, &run).await?;
            }
            let delete = [Op::new(&runs, &key, Action::Delete)];
            if !self.while_removing(service, &delete).await? {
                return Ok(());
            }
        }
        let publications = format!("publications/{service}");
        for (key, _) in self.backend.list(&publications).await? {
            self.backend.delete(&publications, &key).await?;
        }
        let record = self.service(service).await?;
        // Read before the check: the chunks are those of the removed service.
        if !self.while_removing(service, &[]).await? {
            return Ok(());
        }
        for version in record.versions {
            let blobs = version.endpoints.iter().chain(&version.clients);
            for blob in blobs.chain(version.externals.values()) {
                self.delete_blob(blob).await?;
            }
        }
        for attempt in 0..ATTEMPTS {
            let mut names = self.latest::<Names>(META, NAMES).await?;
            if !names.value.get(service).is_some_and(|e| e.removing) {
                return Ok(());
            }
            names.value.remove(service);
            let mut changes = Changes::default();
            self.replacing(&mut changes, &names).await?;
            changes.ops.extend([
                Op::new(SERVICES, service, Action::Delete),
                Op::new(FAULTS, service, Action::Delete),
            ]);
            changes
                .replaced
                .extend(self.latest::<Service>(SERVICES, service).await?.blob);
            if self.apply(changes).await? {
                return Ok(());
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    /// Gives the services of the grants of earlier releases their team: with several grants the
    /// first team by name, as key-value teams have no number. Safe to run again.
    pub(super) async fn adopt_grants(&self) -> Result<()> {
        let teams = self.teams_record().await?;
        if teams.teams.values().all(|team| team.grants.is_empty()) {
            return Ok(());
        }
        self.update::<Names, ()>(META, NAMES, |names| {
            let mut changed = false;
            for (team, record) in &teams.teams {
                for service in &record.grants {
                    if let Some(entry) = names.get_mut(service).filter(|e| e.team.is_none()) {
                        entry.team = Some(team.clone());
                        changed = true;
                    }
                }
            }
            Ok((changed, ()))
        })
        .await?;
        self.change_teams(|record| {
            record
                .teams
                .values_mut()
                .for_each(|team| team.grants.clear());
            Ok((true, ()))
        })
        .await
    }

    /// The names a call may use to mean this service.
    pub(super) async fn names_of(&self, service: &ServiceName) -> Result<(String, Option<String>)> {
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

    /// The steps that record an event of the outage history.
    async fn event_step(&self, changes: &mut Changes, event: &FaultEvent) -> Result<()> {
        let (record, blob) = self.pack(event).await?;
        let events = events_of(&event.service);
        changes
            .ops
            .push(Op::new(&events, &event.id, Action::Put(record)));
        changes.written.extend(blob);
        Ok(())
    }

    /// The mark and its history entry: both, or neither.
    async fn mark(
        &self,
        service: &ServiceName,
        actor: &Actor,
        event: FaultEvent,
        details: &FaultDetails,
    ) -> Result<()> {
        let mark = Mark {
            set_by: actor.to_string(),
            set_at: event.at,
            description: details.description.clone(),
            severity: details.severity,
        };
        for attempt in 0..ATTEMPTS {
            let mut changes = Changes {
                ops: self.permit(service.as_str(), actor.token()).await?,
                ..Changes::default()
            };
            // A mark is small: never in chunks.
            let (record, _) = self.pack(&mark).await?;
            changes
                .ops
                .push(Op::new(FAULTS, service.as_str(), Action::Put(record)));
            self.event_step(&mut changes, &event).await?;
            if self.apply(changes).await? {
                return Ok(());
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    /// The services whose history is asked for.
    pub(super) async fn history_of(&self, service: Option<&ServiceName>) -> Result<Vec<String>> {
        Ok(match service {
            Some(service) => vec![service.to_string()],
            None => {
                let mut all: BTreeSet<String> = self.read(META, ARCHIVED).await?;
                all.extend(self.names().await?.into_keys());
                all.into_iter().collect()
            }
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

    pub(super) async fn stored_runs(&self, service: &str) -> Result<Vec<StoredRun>> {
        Ok(self
            .all::<StoredRun>(&runs_of(service))
            .await?
            .into_iter()
            .map(|(_, run)| run)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-169
    #[test]
    fn a_mark_written_without_details_is_high_and_says_nothing() {
        let stored = r#"{"set_by":"operator","set_at":"2026-01-01T00:00:00Z"}"#;
        let mark: Mark = serde_json::from_str(stored).unwrap();
        assert_eq!(mark.description, "");
        assert_eq!(mark.severity, Severity::High);
    }
}
