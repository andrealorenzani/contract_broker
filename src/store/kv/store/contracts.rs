// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `Store` of the key-value engines: definitions, registrations, runs and tokens.

use super::*;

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
