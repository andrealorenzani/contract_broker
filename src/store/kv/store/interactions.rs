// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `MapStore` of the key-value engines: aliases, the map and faults.

use super::*;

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
