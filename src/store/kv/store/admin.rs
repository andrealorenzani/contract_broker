// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `AdminStore` of the key-value engines: teams, tokens and settings.

use super::*;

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
