// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `AdminStore` of the SQL engines with `?` placeholders: teams, tokens and settings.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl AdminStore for SqlStore {
    async fn add_team(&self, team: &TeamName) -> Result<()> {
        let done = sqlx::query(sql(&[INSERT_IGNORE, " teams (name) VALUES (?)"]))
            .bind(team.as_str())
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("team"));
        }
        Ok(())
    }

    async fn add_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        let (mut tx, team_id) = self.lock_team(team).await?;
        let id = insert_token(&mut tx, team_id, token_hash).await?;
        tx.commit().await?;
        Ok(id)
    }

    async fn revoke_token(&self, id: i64) -> Result<bool> {
        let done =
            sqlx::query("UPDATE api_tokens SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL")
                .bind(now())
                .bind(id)
                .execute(&self.pool)
                .await?;
        Ok(done.rows_affected() > 0)
    }

    async fn tokens(&self) -> Result<Vec<TokenInfo>> {
        sqlx::query(
            "SELECT a.id, t.name, a.created_at, a.revoked_at
               FROM api_tokens a JOIN teams t ON t.id = a.team_id ORDER BY a.id",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(TokenInfo {
                id: row.try_get("id")?,
                team: row.try_get("name")?,
                created_at: at(row, "created_at")?,
                revoked_at: maybe_at(row, "revoked_at")?,
            })
        })
        .collect()
    }

    async fn teams(&self) -> Result<Vec<TeamOverview>> {
        let mut services: HashMap<i64, Vec<String>> = HashMap::new();
        for row in sqlx::query(
            "SELECT team_id, name FROM services WHERE team_id IS NOT NULL ORDER BY name",
        )
        .fetch_all(&self.pool)
            .await?
        {
            services
                .entry(row.try_get("team_id")?)
                .or_default()
                .push(row.try_get("name")?);
        }
        sqlx::query(
            "SELECT t.id, t.name, t.removed_at, a.id AS token_id,
                    a.created_at AS token_created_at
               FROM teams t
               LEFT JOIN api_tokens a ON a.team_id = t.id AND a.revoked_at IS NULL
              ORDER BY t.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            let id: Option<i64> = row.try_get("token_id")?;
            let created_at = maybe_at(row, "token_created_at")?;
            Ok(TeamOverview {
                name: row.try_get("name")?,
                removed: row.try_get::<Option<i64>, _>("removed_at")?.is_some(),
                services: services.remove(&row.try_get("id")?).unwrap_or_default(),
                token: id
                    .zip(created_at)
                    .map(|(id, created_at)| ActiveToken { id, created_at }),
            })
        })
        .collect()
    }

    async fn remove_team(&self, team: &TeamName, actor: &Actor) -> Result<()> {
        let (mut tx, id) = self.lock_team(team).await?;
        revoke_active(&mut tx, id).await?;
        // The names are released: no registration may run in between.
        lock(&mut tx, "namespace").await?;
        let services: Vec<String> = sqlx::query_scalar(sql(&[
            "SELECT name FROM services WHERE team_id = ? ORDER BY name",
            FOR_UPDATE,
        ]))
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        for service in &services {
            archive_runs(&mut tx, service, team.as_str()).await?;
            delete_service(&mut tx, service).await?;
        }
        sqlx::query("UPDATE teams SET removed_at = ? WHERE id = ?")
            .bind(now())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let removed = Some(services.join(", ")).filter(|list| !list.is_empty());
        let event = AuditEvent::new(actor, AuditKind::TeamRemoved, team.as_str(), removed, None);
        insert_audit(&mut *tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn assign_service(
        &self,
        service: &ServiceName,
        team: &TeamName,
        actor: &Actor,
    ) -> Result<()> {
        let (mut tx, id) = self.lock_team(team).await?;
        let old = match lock_service(&mut tx, service.as_str()).await? {
            Some(owner) => sqlx::query_scalar("SELECT name FROM teams WHERE id = ?")
                .bind(owner)
                .fetch_optional(&mut *tx)
                .await?,
            None => None,
        };
        sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
            .bind(id)
            .bind(service.as_str())
            .execute(&mut *tx)
            .await?;
        let event = AuditEvent::new(
            actor,
            AuditKind::ServiceReassigned,
            service.as_str(),
            old,
            Some(team.to_string()),
        );
        insert_audit(&mut *tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn replace_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        let (mut tx, team_id) = self.lock_team(team).await?;
        revoke_active(&mut tx, team_id).await?;
        let id = insert_token(&mut tx, team_id, token_hash).await?;
        tx.commit().await?;
        Ok(id)
    }

    async fn team_of_token(&self, token_id: i64) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT t.name FROM api_tokens a JOIN teams t ON t.id = a.team_id WHERE a.id = ?",
        )
        .bind(token_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn revoke_team_token(&self, team: &TeamName) -> Result<bool> {
        let (mut tx, id) = self.lock_team(team).await?;
        let revoked = revoke_active(&mut tx, id).await?;
        tx.commit().await?;
        Ok(revoked)
    }
}
