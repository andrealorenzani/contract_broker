// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `MapStore` of the SQL engines with `?` placeholders: aliases, the map and faults.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl MapStore for SqlStore {
    async fn set_alias(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: Option<i64>,
    ) -> Result<()> {
        let mut tx = self.begin().await?;
        let team = match token_id {
            Some(token) => Some(writing(&mut tx, token).await?),
            None => None,
        };
        lock(&mut tx, "namespace").await?;
        if let Some(team) = team {
            owned(&mut tx, service.as_str(), team).await?;
        }
        if let Some(alias) = alias {
            ensure_service(&mut tx, service.as_str()).await?;
            give_alias(&mut tx, service, alias).await?;
        } else {
            sqlx::query("UPDATE services SET alias = NULL WHERE name = ?")
                .bind(service.as_str())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn resolve_name(&self, name: &ServiceName) -> Result<Option<ServiceName>> {
        let (found, _) = self.names_of(name).await?;
        let known = self.service_known(&found).await?;
        Ok(ServiceName::new(found).ok().filter(|_| known))
    }

    async fn map_data(&self) -> Result<MapData> {
        let services = sqlx::query(
            "SELECT s.name, s.alias, t.name AS team
               FROM services s LEFT JOIN teams t ON t.id = s.team_id ORDER BY s.name",
        )
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                Ok(Node {
                    name: row.try_get("name")?,
                    alias: row.try_get("alias")?,
                    team: row.try_get("team")?,
                })
            })
            .collect::<Result<_>>()?;
        let calls = sqlx::query(
            "SELECT c.service, c.provider, c.calls, c.details
               FROM service_calls c
               JOIN service_versions v ON v.service = c.service AND v.version = c.version
              WHERE NOT EXISTS (SELECT 1 FROM service_versions l
                     WHERE l.service = v.service AND l.clients IS NOT NULL
                       AND (l.created_at > v.created_at
                            OR (l.created_at = v.created_at AND l.seq > v.seq)))
              ORDER BY c.service, c.provider",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(RawCall {
                caller: row.try_get("service")?,
                provider: row.try_get("provider")?,
                count: row.try_get("calls")?,
                details: decode(&row.try_get::<String, _>("details")?)?,
            })
        })
        .collect::<Result<_>>()?;
        Ok(MapData {
            services,
            calls,
            faults: self.faults().await?,
        })
    }

    async fn faults(&self) -> Result<Vec<Fault>> {
        sqlx::query(
            "SELECT service, set_by, set_at, description, severity FROM faults ORDER BY service",
        )
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                Ok(Fault {
                    service: row.try_get("service")?,
                    set_by: row.try_get("set_by")?,
                    set_at: at(row, "set_at")?,
                    description: row.try_get("description")?,
                    severity: Severity::parse(&row.try_get::<String, _>("severity")?)
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    async fn set_fault(
        &self,
        service: &ServiceName,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let event = FaultEvent::new(service.as_str(), EventKind::Set, actor, None);
        self.mark(service, event, actor, details).await
    }

    async fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> Result<()> {
        let affected = Some(affected.to_vec());
        let event = FaultEvent::new(service.as_str(), EventKind::Outage, actor, affected);
        self.mark(service, event, actor, &FaultDetails::default())
            .await
    }

    async fn clear_fault(&self, service: &ServiceName, actor: &Actor) -> Result<bool> {
        let mut tx = self.begin().await?;
        if let Some(token) = actor.token() {
            let team = writing(&mut tx, token).await?;
            owned(&mut tx, service.as_str(), team).await?;
        }
        let done = sqlx::query("DELETE FROM faults WHERE service = ?")
            .bind(service.as_str())
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() > 0 {
            let event = FaultEvent::new(service.as_str(), EventKind::Clear, actor, None);
            add_event(&mut tx, &event).await?;
            tx.commit().await?;
            return Ok(true);
        }
        drop(tx);
        if self.service_known(service.as_str()).await? {
            Ok(false)
        } else {
            Err(StoreError::Unknown("service"))
        }
    }
}
