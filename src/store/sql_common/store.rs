// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `Store` of the SQL engines with `?` placeholders: definitions, registrations, runs and tokens.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl Store for SqlStore {
    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    fn database_status(&self) -> DatabaseStatus {
        DatabaseStatus::Connected(self.info.clone())
    }

    async fn access(&self, token_hash: &[u8], service: &str) -> Result<Option<Access>> {
        let row = sqlx::query(
            "SELECT t.id, t.revoked_at,
                    (SELECT COUNT(*) FROM services s WHERE s.name = ?) AS known,
                    (SELECT COUNT(*) FROM services s
                      WHERE s.name = ? AND s.team_id = t.team_id) AS owned
               FROM api_tokens t WHERE t.token_hash = ?",
        )
        .bind(service)
        .bind(service)
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(Access {
                token_id: row.try_get("id")?,
                revoked: row.try_get::<Option<i64>, _>("revoked_at")?.is_some(),
                known: row.try_get::<i64, _>("known")? > 0,
                owned: row.try_get::<i64, _>("owned")? > 0,
            })
        })
        .transpose()
    }

    async fn register(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: i64,
    ) -> Result<Registration> {
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        lock(&mut tx, "namespace").await?;
        let owner: Option<Option<i64>> =
            sqlx::query_scalar("SELECT team_id FROM services WHERE name = ?")
                .bind(service.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let outcome = match owner {
            Some(Some(owner)) if owner != team => return Ok(Registration::OtherTeam),
            Some(Some(_)) => Registration::Owned,
            Some(None) => {
                sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
                    .bind(team)
                    .bind(service.as_str())
                    .execute(&mut *tx)
                    .await?;
                Registration::Registered
            }
            None => {
                ensure_service(&mut tx, service.as_str()).await?;
                sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
                    .bind(team)
                    .bind(service.as_str())
                    .execute(&mut *tx)
                    .await?;
                Registration::Registered
            }
        };
        if let Some(alias) = alias {
            give_alias(&mut tx, service, alias).await?;
        }
        tx.commit().await?;
        Ok(outcome)
    }

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        self.store_definition(service, version, publication, document, Writing::Token(token_id))
            .await
    }

    async fn import_endpoints(
        &self,
        service: &ServiceName,
        version: &Version,
        document: &Value,
        username: &str,
    ) -> Result<()> {
        let writer = Writing::Account(username);
        self.store_definition(service, version, &Publication::Endpoints, document, writer)
            .await
    }

    async fn deploy(
        &self,
        service: &ServiceName,
        environment: &Environment,
        version: &Version,
        token_id: i64,
    ) -> Result<()> {
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        owned(&mut tx, service.as_str(), team).await?;
        let published: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM service_versions WHERE service = ? AND version = ?",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .fetch_one(&mut *tx)
        .await?;
        if published == 0 {
            return Err(StoreError::Unknown("version"));
        }
        sqlx::query(UPSERT_DEPLOYMENT)
            .bind(service.as_str())
            .bind(environment.as_str())
            .bind(version.as_str())
            .bind(token_id)
            .bind(now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn services(&self) -> Result<Vec<ServiceInfo>> {
        sqlx::query(
            "SELECT s.name, s.created_at, t.name AS team
               FROM services s LEFT JOIN teams t ON t.id = s.team_id ORDER BY s.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(ServiceInfo {
                name: row.try_get("name")?,
                created_at: at(row, "created_at")?,
                team: row.try_get("team")?,
            })
        })
        .collect()
    }

    async fn service_exists(&self, service: &ServiceName) -> Result<bool> {
        self.service_known(service.as_str()).await
    }

    async fn versions(&self, service: &ServiceName) -> Result<Vec<VersionInfo>> {
        sqlx::query(
            "SELECT version, created_at, endpoints_at, clients_at FROM service_versions
              WHERE service = ? ORDER BY created_at DESC, seq DESC",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(VersionInfo {
                version: row.try_get("version")?,
                created_at: at(row, "created_at")?,
                endpoints_published_at: maybe_at(row, "endpoints_at")?,
                clients_published_at: maybe_at(row, "clients_at")?,
            })
        })
        .collect()
    }

    async fn document(
        &self,
        service: &ServiceName,
        version: &str,
        kind: DocumentKind,
    ) -> Result<Option<Value>> {
        let statement = match kind {
            DocumentKind::Endpoints => {
                "SELECT endpoints FROM service_versions WHERE service = ? AND version = ?"
            }
            DocumentKind::Clients => {
                "SELECT clients FROM service_versions WHERE service = ? AND version = ?"
            }
        };
        let found: Option<Option<String>> = sqlx::query_scalar(statement)
            .bind(service.as_str())
            .bind(version)
            .fetch_optional(&self.pool)
            .await?;
        found.flatten().map(|text| decode(&text)).transpose()
    }

    async fn external(
        &self,
        service: &ServiceName,
        version: &Version,
        provider: &ProviderName,
    ) -> Result<Option<Value>> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT document FROM external_swaggers
              WHERE service = ? AND version = ? AND provider = ?",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(provider.as_str())
        .fetch_optional(&self.pool)
        .await?;
        found.map(|text| decode(&text)).transpose()
    }

    async fn deployments(&self, service: &ServiceName) -> Result<Vec<Deployment>> {
        sqlx::query(
            "SELECT environment, version, deployed_at FROM deployments
              WHERE service = ? ORDER BY environment",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Deployment {
                environment: row.try_get("environment")?,
                version: row.try_get("version")?,
                deployed_at: at(row, "deployed_at")?,
            })
        })
        .collect()
    }

    async fn deployed_version(
        &self,
        service: &ServiceName,
        environment: &Environment,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT version FROM deployments WHERE service = ? AND environment = ?",
        )
        .bind(service.as_str())
        .bind(environment.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn latest_endpoints_version(&self, service: &ServiceName) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT version FROM service_versions
              WHERE service = ? AND endpoints IS NOT NULL
              ORDER BY created_at DESC, seq DESC LIMIT 1",
        )
        .bind(service.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn consumers(
        &self,
        provider: &ServiceName,
        environment: &Environment,
    ) -> Result<Vec<Consumer>> {
        let names = self.names_of(provider).await?;
        sqlx::query(
            "SELECT s.name AS service, v.version, d.version IS NOT NULL AS deployed, v.clients
               FROM services s
               LEFT JOIN deployments d ON d.service = s.name AND d.environment = ?
               JOIN service_versions v ON v.service = s.name AND v.version = COALESCE(d.version,
                    (SELECT l.version FROM service_versions l
                      WHERE l.service = s.name AND l.clients IS NOT NULL
                      ORDER BY l.created_at DESC, l.seq DESC LIMIT 1))
              WHERE EXISTS (SELECT 1 FROM service_calls c
                             WHERE c.service = v.service AND c.version = v.version
                               AND (c.provider = ? OR c.provider = ?))
              ORDER BY s.name",
        )
        .bind(environment.as_str())
        .bind(&names.0)
        .bind(&names.1)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Consumer {
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                deployed: row.try_get::<i64, _>("deployed")? != 0,
                definition: decode(&row.try_get::<String, _>("clients")?)?,
            })
        })
        .collect()
    }

    async fn clients_of(&self, service: &ServiceName) -> Result<Vec<ActiveClients>> {
        self.active_clients(Some(service.as_str()), None).await
    }

    async fn callers_of(&self, provider: &ServiceName) -> Result<Vec<ActiveClients>> {
        let names = self.names_of(provider).await?;
        self.active_clients(None, Some(&names)).await
    }

    async fn add_run(
        &self,
        service: &ServiceName,
        version: &Version,
        run: &NewRun,
        token_id: i64,
    ) -> Result<i64> {
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        owned(&mut tx, service.as_str(), team).await?;
        let done = sqlx::query(
            "INSERT INTO verification_runs
                 (service, version, environment, outcome, token_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(run.environment.as_str())
        .bind(run.outcome.as_str())
        .bind(token_id)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        let id = inserted_id(&done);
        for finding in &run.findings {
            sqlx::query(
                "INSERT INTO verification_findings
                     (run_id, check_name, status, consumer, provider, call_text,
                      counterpart_version, message)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(finding.check.as_str())
            .bind(finding.status.as_str())
            .bind(&finding.consumer)
            .bind(&finding.provider)
            .bind(&finding.call)
            .bind(&finding.counterpart_version)
            .bind(&finding.message)
            .execute(&mut *tx)
            .await?;
        }
        for ((consumer, provider), failed) in verification::pairs(&run.findings) {
            sqlx::query(UPSERT_LATEST)
                .bind(consumer)
                .bind(provider)
                .bind(id)
                .bind(failed)
                .bind(now())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    async fn runs(&self, service: &ServiceName, limit: i64) -> Result<Vec<Run>> {
        self.run_rows(service, 0, limit).await
    }

    async fn runs_page(
        &self,
        service: &ServiceName,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Run>, i64)> {
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM verification_runs WHERE service = ?")
                .bind(service.as_str())
                .fetch_one(&self.pool)
                .await?;
        Ok((self.run_rows(service, offset, limit).await?, total))
    }

    async fn badge_pairs(&self, service: &ServiceName) -> Result<Vec<BadgePair>> {
        let (name, alias) = self.names_of(service).await?;
        let rows = sqlx::query(
            "SELECT consumer, run_id, failed FROM verification_latest
              WHERE provider = ? OR provider = ?",
        )
        .bind(name)
        .bind(alias)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok((
                row.try_get("consumer")?,
                row.try_get("run_id")?,
                row.try_get("failed")?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
        Ok(verification::latest_per_consumer(rows))
    }
}
