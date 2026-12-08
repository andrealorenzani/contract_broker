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

impl<B: KvBackend> Store for KvStore<B> {
    async fn ping(&self) -> Result<()> {
        // The marker written at the first start: one small record on every engine.
        self.backend.get("meta", "schema").await?;
        Ok(())
    }

    fn database_status(&self) -> DatabaseStatus {
        DatabaseStatus::Connected(self.info.clone())
    }

    async fn access(&self, token_hash: &[u8], service: &str) -> Result<Option<Access>> {
        let record = self.teams_record().await?;
        let found = record.teams.iter().find_map(|(name, team)| {
            let token = team.tokens.iter().find(|t| t.hash == token_hash)?;
            Some((name, token.id, token.revoked.is_some()))
        });
        let Some((team, token_id, revoked)) = found else {
            return Ok(None);
        };
        let names = self.names().await?;
        let entry = names.get(service);
        Ok(Some(Access {
            token_id,
            revoked,
            known: entry.is_some(),
            owned: entry.is_some_and(|e| e.team.as_ref() == Some(team)),
        }))
    }

    async fn register(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: i64,
    ) -> Result<Registration> {
        for attempt in 0..ATTEMPTS {
            let teams = self.latest::<Teams>(META, TEAMS).await?;
            let team = teams.value.writer(token_id)?.to_owned();
            let mut names = self.latest::<Names>(META, NAMES).await?;
            let (outcome, mut entry) = match names.value.get(service.as_str()) {
                Some(entry) => match &entry.team {
                    Some(owner) if *owner != team => return Ok(Registration::OtherTeam),
                    // Its removal is being finished.
                    _ if entry.removing => return Ok(Registration::OtherTeam),
                    Some(_) => (Registration::Owned, entry.clone()),
                    None => (Registration::Registered, entry.clone()),
                },
                None => {
                    if lookup(&names.value, service.as_str()).is_some() {
                        return Err(StoreError::NameTaken(service.to_string()));
                    }
                    let entry = Name {
                        alias: None,
                        team: None,
                        created: Utc::now(),
                        removing: false,
                    };
                    (Registration::Registered, entry)
                }
            };
            if let Some(alias) = alias {
                check_alias(&names.value, service, alias)?;
                entry.alias = Some(alias.to_string());
            }
            if outcome == Registration::Owned && alias.is_none() {
                return Ok(outcome);
            }
            entry.team = Some(team);
            names.value.insert(service.to_string(), entry);
            // Name, alias and owner change together, while the token is still active.
            let mut changes = Changes::default();
            changes.ops.extend(teams.unchanged());
            self.replacing(&mut changes, &names).await?;
            if self.apply(changes).await? {
                return Ok(outcome);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        self.store_definition(
            service,
            version,
            publication,
            document,
            Writing::Token(token_id),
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
        self.write_service(service.as_str(), Some(token_id), |record| {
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
            Ok(())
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
                team: entry.team,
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
        self.permit(service.as_str(), Some(token_id)).await?;
        // A refused run leaves a gap in the numbers, nothing else.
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
            team: None,
        };
        let (runs, key) = (runs_of(service.as_str()), format!("{id:020}"));
        let pairs = by_provider(&run.findings);
        // The summaries change in the same step as the run, as far as one step can hold them.
        let (together, after) = pairs.split_at(pairs.len().min(PAIRS_IN_STEP));
        for attempt in 0..ATTEMPTS {
            let mut changes = Changes {
                ops: self.permit(service.as_str(), Some(token_id)).await?,
                ..Changes::default()
            };
            let (record, blob) = self.pack(&stored).await?;
            changes.ops.push(Op::new(&runs, &key, Action::Put(record)));
            changes.written.extend(blob);
            for (provider, consumers) in together {
                self.pairs_step(&mut changes, provider, id, consumers)
                    .await?;
            }
            if self.apply(changes).await? {
                for (provider, consumers) in after {
                    self.add_pairs(provider, id, consumers).await?;
                }
                return Ok(id);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    async fn runs(&self, service: &ServiceName, limit: i64) -> Result<Vec<Run>> {
        Ok(self.runs_page(service, 0, limit).await?.0)
    }

    async fn runs_page(
        &self,
        service: &ServiceName,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Run>, i64)> {
        let mut runs = self.stored_runs(service.as_str()).await?;
        runs.sort_by_key(|run| std::cmp::Reverse(run.id));
        let total = i64::try_from(runs.len()).unwrap_or(i64::MAX);
        let page = runs
            .into_iter()
            .skip(usize::try_from(offset).unwrap_or(0))
            .take(usize::try_from(limit).unwrap_or(0))
            .map(|run| Run {
                id: run.id,
                version: run.version,
                environment: run.environment,
                outcome: run.outcome,
                created_at: run.created,
                findings: run.findings,
            })
            .collect();
        Ok((page, total))
    }

    async fn badge_pairs(&self, service: &ServiceName) -> Result<Vec<BadgePair>> {
        let (name, alias) = self.names_of(service).await?;
        let mut rows = Vec::new();
        for provider in std::iter::once(name).chain(alias) {
            let consumers: Pairs = self.read(PAIRS, &provider).await?;
            rows.extend(
                consumers
                    .into_iter()
                    .map(|(consumer, latest)| (consumer, latest.run, latest.failed)),
            );
        }
        Ok(verification::latest_per_consumer(rows))
    }

    async fn import_endpoints(
        &self,
        service: &ServiceName,
        version: &Version,
        document: &Value,
        username: &str,
    ) -> Result<()> {
        self.ensure_name(service).await?;
        let writer = Writing::Account(username);
        self.store_definition(service, version, &Publication::Endpoints, document, writer)
            .await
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
        let names = self.names().await?;
        Ok(self
            .teams_record()
            .await?
            .teams
            .into_iter()
            .map(|(name, team)| TeamOverview {
                removed: team.removed,
                token: team.active().map(|token| ActiveToken {
                    id: token.id,
                    created_at: token.created,
                }),
                services: names
                    .iter()
                    .filter(|(_, entry)| entry.team.as_ref() == Some(&name))
                    .map(|(service, _)| service.clone())
                    .collect(),
                name,
            })
            .collect())
    }

    async fn remove_team(&self, team: &TeamName, actor: &Actor) -> Result<()> {
        for attempt in 0..ATTEMPTS {
            let mut teams = self.latest::<Teams>(META, TEAMS).await?;
            let record = teams.value.team(team)?;
            record.revoke_active();
            record.removed = true;
            // In one step: the token dies, no team writes, and its services disappear.
            let mut names = self.latest::<Names>(META, NAMES).await?;
            let mut marked = Vec::new();
            for (service, entry) in &mut names.value {
                if entry.team.as_deref() == Some(team.as_str()) {
                    entry.removing = true;
                    marked.push(service.clone());
                }
            }
            let mut changes = Changes::default();
            let removed = Some(marked.join(", ")).filter(|list| !list.is_empty());
            let event =
                AuditEvent::new(actor, AuditKind::TeamRemoved, team.as_str(), removed, None);
            self.audit_step(&mut changes, &event).await?;
            self.replacing(&mut changes, &teams).await?;
            // Written even when unchanged: a registration made meanwhile must not be missed.
            self.replacing(&mut changes, &names).await?;
            if !marked.is_empty() {
                let mut archived = self.latest::<BTreeSet<String>>(META, ARCHIVED).await?;
                archived.value.extend(marked);
                self.replacing(&mut changes, &archived).await?;
            }
            if self.apply(changes).await? {
                // Then what is stored for them is deleted, step by step.
                return self.sweep().await;
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    async fn assign_service(
        &self,
        service: &ServiceName,
        team: &TeamName,
        actor: &Actor,
    ) -> Result<()> {
        for attempt in 0..ATTEMPTS {
            let mut teams = self.latest::<Teams>(META, TEAMS).await?;
            teams.value.team(team)?;
            let mut names = self.latest::<Names>(META, NAMES).await?;
            let old = names
                .value
                .get_mut(service.as_str())
                .filter(|entry| !entry.removing)
                .ok_or(StoreError::Unknown("service"))?
                .team
                .replace(team.to_string());
            let mut changes = Changes::default();
            let event = AuditEvent::new(
                actor,
                AuditKind::ServiceReassigned,
                service.as_str(),
                old,
                Some(team.to_string()),
            );
            self.audit_step(&mut changes, &event).await?;
            changes.ops.extend(teams.unchanged());
            self.replacing(&mut changes, &names).await?;
            if self.apply(changes).await? {
                return Ok(());
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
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

    async fn add_user(&self, username: &Username, password_hash: &str, role: Role) -> Result<()> {
        self.change_accounts(|record| {
            if record.users.contains_key(username.as_str()) {
                return Err(StoreError::Exists("account"));
            }
            record.add(username, password_hash, role, true);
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
    async fn set_alias(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: Option<i64>,
    ) -> Result<()> {
        for attempt in 0..ATTEMPTS {
            // With a token: only for a service of its team, which this never creates.
            let mut changes = Changes::default();
            let mut team = None;
            if let Some(id) = token_id {
                let teams = self.latest::<Teams>(META, TEAMS).await?;
                team = Some(teams.value.writer(id)?.to_owned());
                changes.ops.extend(teams.unchanged());
            }
            let mut names = self.latest::<Names>(META, NAMES).await?;
            if team.is_some() {
                // The names record is the one replaced below: its condition is enough.
                let entry = names.value.get(service.as_str()).filter(|e| !e.removing);
                let entry = entry.ok_or(StoreError::Unknown("service"))?;
                if entry.team != team {
                    return Err(StoreError::NotOwner);
                }
            }
            let names_value = &mut names.value;
            if names_value
                .get(service.as_str())
                .is_some_and(|e| e.removing)
            {
                return Err(StoreError::Unknown("service"));
            }
            if let Some(alias) = alias {
                check_alias(names_value, service, alias)?;
                if !names_value.contains_key(service.as_str()) {
                    if lookup(names_value, service.as_str()).is_some() {
                        return Err(StoreError::NameTaken(service.to_string()));
                    }
                    names_value.insert(
                        service.to_string(),
                        Name {
                            alias: None,
                            team: None,
                            created: Utc::now(),
                            removing: false,
                        },
                    );
                }
            }
            match names_value.get_mut(service.as_str()) {
                Some(entry) => entry.alias = alias.map(ServiceName::to_string),
                None => return Ok(()),
            }
            self.replacing(&mut changes, &names).await?;
            if self.apply(changes).await? {
                return Ok(());
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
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
                    team: entry.team,
                })
                .collect(),
            calls,
            faults: self.faults().await?,
        })
    }

    async fn faults(&self) -> Result<Vec<Fault>> {
        let names = self.names().await?;
        let mut faults: Vec<Fault> = self
            .all::<Mark>(FAULTS)
            .await?
            .into_iter()
            // A service being removed is not shown.
            .filter(|(service, _)| names.contains_key(service))
            .map(|(service, mark)| Fault {
                service,
                set_by: mark.set_by,
                set_at: mark.set_at,
                description: mark.description,
                severity: mark.severity,
            })
            .collect();
        faults.sort_by(|a, b| a.service.cmp(&b.service));
        Ok(faults)
    }

    async fn set_fault(
        &self,
        service: &ServiceName,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let event = FaultEvent::new(service.as_str(), EventKind::Set, actor, None);
        self.mark(service, actor, event, details).await
    }

    async fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> Result<()> {
        let affected = Some(affected.to_vec());
        let event = FaultEvent::new(service.as_str(), EventKind::Outage, actor, affected);
        self.mark(service, actor, event, &FaultDetails::default())
            .await
    }

    async fn clear_fault(&self, service: &ServiceName, actor: &Actor) -> Result<bool> {
        for attempt in 0..ATTEMPTS {
            let mut changes = Changes {
                ops: self.permit(service.as_str(), actor.token()).await?,
                ..Changes::default()
            };
            let mark = self
                .latest::<Option<Mark>>(FAULTS, service.as_str())
                .await?;
            let Some(version) = mark.version else {
                return Ok(false);
            };
            changes
                .ops
                .push(Op::new(FAULTS, service.as_str(), Action::DeleteAt(version)));
            let event = FaultEvent::new(service.as_str(), EventKind::Clear, actor, None);
            self.event_step(&mut changes, &event).await?;
            if self.apply(changes).await? {
                return Ok(true);
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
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
            let mut stored = self.stored_runs(&name).await?;
            let archived = self.all::<StoredRun>(&archive_of(&name)).await?;
            stored.extend(archived.into_iter().map(|(_, run)| run));
            runs.extend(
                stored
                    .into_iter()
                    .filter(|run| run.outcome == Status::Fail)
                    .filter(|run| before.is_none_or(|before| run.id < before)),
            );
        }
        runs.sort_by_key(|run| std::cmp::Reverse(run.id));
        // A removal interrupted between the copy and the deletion leaves both.
        runs.dedup_by_key(|run| run.id);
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
