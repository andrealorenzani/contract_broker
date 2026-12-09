// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `HistoryStore` of the key-value engines: deployments and runs over time.

use super::*;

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
