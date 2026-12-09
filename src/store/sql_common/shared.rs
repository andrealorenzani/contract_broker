// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The methods of `SqlStore` the traits share: transactions, locks, definitions, runs and fault marks.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl SqlStore {
    async fn begin(&self) -> Result<Tx> {
        Ok(self.pool.begin_with(BEGIN).await?)
    }

    /// Closes every connection.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Starts a transaction that holds the row of a team which is not removed.
    async fn lock_team(&self, team: &TeamName) -> Result<(Tx, i64)> {
        let mut tx = self.begin().await?;
        let id = sqlx::query_scalar(sql(&[
            "SELECT id FROM teams WHERE name = ? AND removed_at IS NULL",
            FOR_UPDATE,
        ]))
        .bind(team.as_str())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Unknown("team"))?;
        Ok((tx, id))
    }

    async fn service_known(&self, name: &str) -> Result<bool> {
        let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name = ?")
            .bind(name)
            .fetch_one(&self.pool)
            .await?;
        Ok(found > 0)
    }

    /// The name of the service with this name or alias (a name wins) and its alias.
    async fn names_of(&self, name: &ServiceName) -> Result<(String, String)> {
        let row = sqlx::query(
            "SELECT name, alias FROM services WHERE name = ? OR alias = ?
              ORDER BY (name = ?) DESC LIMIT 1",
        )
        .bind(name.as_str())
        .bind(name.as_str())
        .bind(name.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok((name.to_string(), name.to_string()));
        };
        let found: String = row.try_get("name")?;
        let alias: Option<String> = row.try_get("alias")?;
        let alias = alias.unwrap_or_else(|| found.clone());
        Ok((found, alias))
    }

    async fn change_account(&self, username: &Username, change: Change) -> Result<()> {
        let mut tx = self.begin().await?;
        let admins: Vec<i64> = sqlx::query_scalar(sql(&[
            "SELECT id FROM users WHERE role = 'admin' AND disabled = FALSE ORDER BY id",
            FOR_UPDATE,
        ]))
        .fetch_all(&mut *tx)
        .await?;
        let id = lock_user(&mut tx, username).await?;
        let removes_admin = match change {
            Change::Role(role) => role != Role::Admin,
            Change::Disabled(disabled) => disabled,
        };
        if removes_admin && admins == [id] {
            return Err(StoreError::LastAdmin);
        }
        let query = match change {
            Change::Role(role) => {
                sqlx::query("UPDATE users SET role = ? WHERE id = ?").bind(role.as_str())
            }
            Change::Disabled(disabled) => {
                sqlx::query("UPDATE users SET disabled = ? WHERE id = ?").bind(disabled)
            }
        };
        query.bind(id).execute(&mut *tx).await?;
        if matches!(change, Change::Disabled(true)) {
            end_sessions(&mut tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn active_clients(
        &self,
        service: Option<&str>,
        provider: Option<&(String, String)>,
    ) -> Result<Vec<ActiveClients>> {
        let (first, second) = provider.map(|(a, b)| (a.as_str(), b.as_str())).unzip();
        let rows = sqlx::query(
            "SELECT v.service, v.version, v.clients,
                    (SELECT COUNT(*) FROM service_versions l
                      WHERE l.service = v.service AND l.clients IS NOT NULL
                        AND (l.created_at > v.created_at
                             OR (l.created_at = v.created_at AND l.seq > v.seq))) AS newer
               FROM service_versions v
              WHERE v.clients IS NOT NULL
                AND (? IS NULL OR v.service = ?)
                AND (? IS NULL OR EXISTS (SELECT 1 FROM service_calls c
                      WHERE c.service = v.service AND c.version = v.version
                        AND (c.provider = ? OR c.provider = ?)))
              ORDER BY v.service, v.created_at DESC, v.seq DESC",
        )
        .bind(service)
        .bind(service)
        .bind(first)
        .bind(first)
        .bind(second)
        .fetch_all(&self.pool)
        .await?;
        let mut environments: HashMap<(String, String), Vec<String>> = HashMap::new();
        for row in sqlx::query(
            "SELECT service, version, environment FROM deployments ORDER BY environment",
        )
        .fetch_all(&self.pool)
        .await?
        {
            environments
                .entry((row.try_get("service")?, row.try_get("version")?))
                .or_default()
                .push(row.try_get("environment")?);
        }
        let mut active = Vec::new();
        for row in rows {
            let key: (String, String) = (row.try_get("service")?, row.try_get("version")?);
            let environments = environments.remove(&key).unwrap_or_default();
            let latest = row.try_get::<i64, _>("newer")? == 0;
            if latest || !environments.is_empty() {
                active.push(ActiveClients {
                    service: key.0,
                    version: key.1,
                    latest,
                    environments,
                    definition: decode(&row.try_get::<String, _>("clients")?)?,
                });
            }
        }
        Ok(active)
    }

    async fn findings(
        &self,
        ids: &[i64],
        failed_only: bool,
    ) -> Result<HashMap<i64, Vec<Finding>>> {
        let mut found: HashMap<i64, Vec<Finding>> = HashMap::new();
        if ids.is_empty() {
            return Ok(found);
        }
        let mut query = QueryBuilder::<Db>::new(
            "SELECT run_id, check_name, status, consumer, provider, call_text,
                    counterpart_version, message
               FROM verification_findings WHERE run_id IN (",
        );
        let mut list = query.separated(", ");
        for id in ids {
            list.push_bind(*id);
        }
        query.push(if failed_only {
            ") AND status = 'fail' ORDER BY id"
        } else {
            ") ORDER BY id"
        });
        for row in query.build().fetch_all(&self.pool).await? {
            found
                .entry(row.try_get("run_id")?)
                .or_default()
                .push(finding(&row)?);
        }
        Ok(found)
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
        let text = encode(document)?;
        let digest = definitions::digest(document);
        let mut tx = self.begin().await?;
        // The team and the token of a build, or the account of a browser import.
        let (team, token_id, account_id) = match writer {
            Writing::Token(token_id) => {
                let team = writing(&mut tx, token_id).await?;
                owned(&mut tx, service.as_str(), team).await?;
                (Some(team), Some(token_id), None)
            }
            Writing::Account(username) => {
                ensure_service(&mut tx, service.as_str()).await?;
                lock_service(&mut tx, service.as_str()).await?;
                let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(StoreError::Unknown("user"))?;
                (None, None, Some(id))
            }
        };
        sqlx::query(sql(&[
            INSERT_IGNORE,
            " service_versions (service, version, created_at) VALUES (?, ?, ?)",
        ]))
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(now())
        .execute(&mut *tx)
        .await?;
        let previous = previous(&mut tx, service.as_str(), version.as_str(), publication).await?;
        if let Some((Some(old), None)) = &previous
            && definitions::digest(&decode(old)?) == digest
        {
            // Published before the digests were kept: it gets one now, and nothing else.
            set_digest(&mut tx, service.as_str(), version.as_str(), publication, &digest).await?;
            tx.commit().await?;
            return Ok(());
        }
        let replaced = match previous {
            Some((_, Some(old))) if old == digest => return Ok(()),
            Some((Some(old), None)) => Some(definitions::digest(&decode(&old)?)),
            Some((_, old)) => old,
            None => None,
        };
        let (kind, provider) = match publication {
            Publication::Endpoints => ("endpoints", None),
            Publication::Clients => ("clients", None),
            Publication::External(provider) => ("external_swagger", Some(provider.as_str())),
        };
        let column = match publication {
            Publication::Endpoints => Some(
                "UPDATE service_versions SET endpoints = ?, endpoints_at = ?
                  WHERE service = ? AND version = ?",
            ),
            Publication::Clients => Some(
                "UPDATE service_versions SET clients = ?, clients_at = ?
                  WHERE service = ? AND version = ?",
            ),
            Publication::External(_) => None,
        };
        if let Some(update) = column {
            sqlx::query(update)
                .bind(&text)
                .bind(now())
                .bind(service.as_str())
                .bind(version.as_str())
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(UPSERT_EXTERNAL)
                .bind(service.as_str())
                .bind(version.as_str())
                .bind(provider)
                .bind(&text)
                .bind(now())
                .execute(&mut *tx)
                .await?;
        }
        set_digest(&mut tx, service.as_str(), version.as_str(), publication, &digest).await?;
        if let Some(old) = replaced {
            let actor = match (writer, team, token_id) {
                (Writing::Token(_), Some(team), Some(token_id)) => {
                    let name: String = sqlx::query_scalar("SELECT name FROM teams WHERE id = ?")
                        .bind(team)
                        .fetch_one(&mut *tx)
                        .await?;
                    Actor::Team(name, token_id)
                }
                (Writing::Account(username), ..) => Actor::Account(username.to_owned()),
                _ => Actor::Operator,
            };
            let event = AuditEvent::replaced(
                &actor,
                service.as_str(),
                version.as_str(),
                &publication.words(),
                &old,
                &digest,
            );
            insert_audit(&mut *tx, &event).await?;
        }
        if *publication == Publication::Clients {
            record_calls(&mut tx, service.as_str(), version.as_str(), document).await?;
        }
        sqlx::query(
            "INSERT INTO publications
                 (service, version, kind, provider, token_id, account_id, published_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(kind)
        .bind(provider)
        .bind(token_id)
        .bind(account_id)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn run_rows(&self, service: &ServiceName, offset: i64, limit: i64) -> Result<Vec<Run>> {
        let mut runs: Vec<Run> = sqlx::query(
            "SELECT id, version, environment, outcome, created_at FROM verification_runs
              WHERE service = ? ORDER BY id DESC LIMIT ? OFFSET ?",
        )
        .bind(service.as_str())
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Run {
                id: row.try_get("id")?,
                version: row.try_get("version")?,
                environment: row.try_get("environment")?,
                outcome: Status::from_db(&row.try_get::<String, _>("outcome")?),
                created_at: at(row, "created_at")?,
                findings: Vec::new(),
            })
        })
        .collect::<Result<_>>()?;
        let ids: Vec<i64> = runs.iter().map(|run| run.id).collect();
        let mut findings = self.findings(&ids, false).await?;
        for run in &mut runs {
            run.findings = findings.remove(&run.id).unwrap_or_default();
        }
        Ok(runs)
    }

    async fn mark(
        &self,
        service: &ServiceName,
        event: FaultEvent,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let mut tx = self.begin().await?;
        match actor.token() {
            Some(token) => {
                let team = writing(&mut tx, token).await?;
                owned(&mut tx, service.as_str(), team).await?;
            }
            None => {
                lock_service(&mut tx, service.as_str()).await?;
            }
        }
        sqlx::query(UPSERT_FAULT)
            .bind(service.as_str())
            .bind(actor.to_string())
            .bind(event.at.timestamp_micros())
            .bind(&details.description)
            .bind(details.severity.as_str())
            .execute(&mut *tx)
            .await?;
        add_event(&mut tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }
}
