// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What the interface may change about the running broker: the database and the settings file.

use std::{net::SocketAddr, path::Path};

use time::OffsetDateTime;

use crate::{
    app, auth,
    error::ApiError,
    model::Engine,
    settings::{Change, Context, DatabaseConfig, DatabaseSettings},
    store::{
        Actor, AnyStore, AuditEvent, ORPHAN_AGE, PoolSettings, SecurityStore, backend::Backend,
        provision,
    },
    transport::{
        Certificates, HostNames,
        issue::{self, IssueError, SetFiles, SetStatus, Uploaded, Written},
        local_cert::Subject,
    },
};
use std::sync::Arc;

/// Prefix of the launch token.
pub const LAUNCH_PREFIX: &str = "cbl_";
/// Said when the memory store is asked for on a listener that others can reach.
pub const MEMORY_REFUSED: &str = "the memory store works only when the broker listens on a \
     loopback address (127.0.0.1 or ::1): choose a database engine";

/// How the reason of a saved database that cannot be used starts.
pub const UNUSABLE: &str = "cannot use the database";

/// Connects once, without changing a database that exists.
pub async fn test_database(config: &DatabaseConfig) -> Result<(), String> {
    provision::test(config).await
}

/// Connects, creates the database if it is missing, prepares it and creates the first
/// administrator.
pub async fn open_database(
    config: &DatabaseConfig,
    pool: PoolSettings,
) -> Result<AnyStore, String> {
    let open = async {
        let store = provision::open(config, pool).await?;
        app::bootstrap(&store)
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(store)
    };
    let store = open.await.map_err(|error| format!("{UNUSABLE}: {error}"))?;
    clean(&store).await;
    if config.engine() == Some(Engine::Memory) {
        tracing::warn!(
            "the memory store keeps nothing after a restart, and the initial administrator is \
             created again at each start"
        );
    }
    Ok(store)
}

/// Removes what failed publications left. A failure does not stop the broker.
pub async fn clean(store: &AnyStore) {
    match store.purge(ORPHAN_AGE).await {
        Ok(0) => {}
        Ok(parts) => tracing::info!(parts, "removed the data of unfinished publications"),
        Err(error) => tracing::warn!(%error, "cannot remove unused data"),
    }
}

/// Enters a change in the audit history. The change is made already, so a failure is only
/// reported.
pub async fn audit<S: SecurityStore>(store: &S, event: AuditEvent) {
    if let Err(error) = store.add_audit(&event).await {
        tracing::warn!(
            %error,
            setting = %event.subject,
            "the change was not entered in the audit history"
        );
    }
}

/// What the history says of a database: never the password or the address.
fn described(fields: &DatabaseSettings) -> Option<String> {
    let config = DatabaseConfig::Fields(Box::new(fields.clone()));
    let label = config.info()?.label();
    Some(if fields.allow_unencrypted {
        format!("{label}, encryption not required")
    } else {
        label
    })
}

/// The audit entries of a change of the database; a new password is named, never shown.
pub(crate) fn database_events(
    actor: &Actor,
    old: Option<&DatabaseSettings>,
    new: &DatabaseSettings,
) -> Vec<AuditEvent> {
    let mut events = vec![AuditEvent::setting(
        actor,
        "database",
        old.and_then(described),
        described(new),
    )];
    if old.is_none_or(|old| old.password != new.password) && !new.password.is_empty() {
        events.push(AuditEvent::setting(
            actor,
            "database password (changed)",
            None,
            None,
        ));
    }
    events
}

/// The handle of the running broker given to the set-up and settings routes.
#[derive(Debug)]
pub struct Control {
    /// Sources of the settings.
    pub context: Context,
    /// The store that is replaced when the database changes.
    pub backend: Backend,
    /// Digest of the launch token; only the launcher has one.
    launch: Option<[u8; 32]>,
    pool: PoolSettings,
    /// The listener is a loopback address, so the memory store may be chosen.
    memory_allowed: bool,
    /// Further `Host` names of the listeners.
    hosts: HostNames,
    /// The certificate of the HTTPS listener, when it can be reloaded.
    certificates: Option<Arc<Certificates>>,
    /// One change at a time.
    changes: tokio::sync::Mutex<()>,
}

impl Control {
    /// A handle; `launch_token` enables the set-up routes.
    pub fn new(
        context: Context,
        backend: Backend,
        pool: PoolSettings,
        launch_token: Option<&str>,
    ) -> Self {
        Self {
            context,
            backend,
            launch: launch_token.map(auth::hash),
            pool,
            memory_allowed: false,
            hosts: HostNames::default(),
            certificates: None,
            changes: tokio::sync::Mutex::new(()),
        }
    }

    /// Lets the memory store be chosen when the broker listens on this address only to the
    /// machine itself.
    pub fn listening_on(mut self, address: SocketAddr) -> Self {
        self.memory_allowed = address.ip().is_loopback();
        self
    }

    /// Shares the accepted `Host` names with the listeners.
    pub fn with_hosts(mut self, hosts: HostNames) -> Self {
        self.hosts = hosts;
        self
    }

    /// Lets the certificate of the HTTPS listener be reloaded.
    pub fn with_certificates(mut self, certificates: Option<Arc<Certificates>>) -> Self {
        self.certificates = certificates;
        self
    }

    /// The certificate of the HTTPS listener.
    pub fn certificates(&self) -> Option<&Certificates> {
        self.certificates.as_deref()
    }

    /// Reads the certificate and key files again; the current certificate stays on a failure.
    pub async fn reload_certificate(&self, actor: &Actor) -> Result<(), ApiError> {
        let certificates = self.certificates().ok_or_else(|| {
            ApiError::Conflict(
                "this broker does not serve HTTPS with a configured certificate".into(),
            )
        })?;
        let outcome = certificates.reload().map_err(|reason| reason.to_string());
        let said = match &outcome {
            Ok(()) => "reloaded".to_owned(),
            Err(reason) => format!("reload failed: {reason}"),
        };
        let event = AuditEvent::setting(actor, "certificate", None, Some(said));
        audit(&self.backend, event).await;
        outcome.map_err(ApiError::Invalid)
    }

    /// The certificate set of the `tls` folder next to the settings file.
    pub fn certificate_files(&self) -> Result<SetFiles, ApiError> {
        let folder = self
            .context
            .path
            .as_deref()
            .and_then(Path::parent)
            .ok_or_else(|| ApiError::Conflict("no place for the settings is known".into()))?;
        Ok(SetFiles::in_folder(&folder.join("tls")))
    }

    /// What the certificate set holds now; no key content.
    pub fn certificate_status(&self) -> Result<SetStatus, ApiError> {
        Ok(issue::inspect(
            &self.certificate_files()?,
            OffsetDateTime::now_utc(),
        ))
    }

    /// Makes the authority and the server certificate, only where there is none (`renew` false),
    /// or renews them with the authority's key and name. Each outcome goes to the audit history.
    pub async fn write_certificates(
        &self,
        names: &[String],
        subject: &Subject,
        days: u32,
        renew: bool,
        actor: &Actor,
    ) -> Result<Written, ApiError> {
        let _one = self.changes.lock().await;
        let files = self.certificate_files()?;
        let now = OffsetDateTime::now_utc();
        let outcome = if renew {
            issue::renew_with(&files, names, subject, days, now)
        } else {
            issue::write_set_with(&files, names, subject, days, now, false)
        };
        let what = if renew { "renewal" } else { "creation" };
        let said = match &outcome {
            Ok(written) => format!(
                "{what}: server certificate until {}, authority {:?}",
                issue::day(written.ends),
                written.authority
            ),
            Err(error) => format!("{what} failed: {error}"),
        };
        let event = AuditEvent::setting(actor, "certificate", None, Some(said));
        audit(&self.backend, event).await;
        outcome.map_err(|error| match error {
            IssueError::Exists(_) | IssueError::NoAuthority(_) | IssueError::NoAuthorityKey(_) => {
                ApiError::Conflict(error.to_string())
            }
            IssueError::Generate(_) => ApiError::Internal(Box::new(error)),
            other => ApiError::Invalid(other.to_string()),
        })
    }

    /// Replaces the server certificate and key with uploaded ones and reads them again; on a
    /// failure the previous files stay. The key is never logged or audited (REQ-214).
    pub async fn upload_certificate(
        &self,
        certificate: &str,
        key: &str,
        chain: Option<&str>,
        actor: &Actor,
    ) -> Result<Uploaded, ApiError> {
        let _one = self.changes.lock().await;
        let files = self.certificate_files()?;
        let reload = || match self.certificates() {
            Some(certificates) => certificates.reload().map_err(|reason| reason.to_string()),
            // Without a listener to reload the files are simply stored.
            None => Ok(()),
        };
        let outcome = issue::upload(
            &files,
            certificate,
            key,
            chain,
            OffsetDateTime::now_utc(),
            reload,
        );
        let said = match &outcome {
            Ok(done) => format!("upload: server certificate until {}", issue::day(done.ends)),
            Err(error) => format!("upload failed: {error}"),
        };
        let event = AuditEvent::setting(actor, "certificate", None, Some(said));
        audit(&self.backend, event).await;
        outcome.map_err(|error| match error {
            IssueError::Upload(_) | IssueError::Reload(_) => ApiError::Invalid(error.to_string()),
            IssueError::Write { .. } => ApiError::Internal(Box::new(error)),
            other => ApiError::Invalid(other.to_string()),
        })
    }

    /// Whether the memory store may be chosen.
    pub fn memory_allowed(&self) -> bool {
        self.memory_allowed
    }

    /// Whether the set-up page can be used.
    pub fn has_setup(&self) -> bool {
        self.launch.is_some()
    }

    /// Whether `token` is the launch token. Digests are compared, so the time tells nothing.
    pub fn launch_token_matches(&self, token: &str) -> bool {
        self.launch == Some(auth::hash(token))
    }

    /// Checks the fields without saving anything.
    pub async fn test(&self, fields: DatabaseSettings) -> Result<(), ApiError> {
        fields.validate()?;
        if fields.engine == Engine::Memory && !self.memory_allowed {
            return Err(ApiError::Invalid(MEMORY_REFUSED.into()));
        }
        test_database(&DatabaseConfig::Fields(Box::new(fields)))
            .await
            .map_err(ApiError::DatabaseUnreachable)
    }

    /// Tests, connects, saves and replaces the store; nothing is saved when a step fails.
    pub async fn save_database(
        &self,
        mut fields: DatabaseSettings,
        actor: &Actor,
    ) -> Result<(), ApiError> {
        self.context.check_database_editable()?;
        let _one = self.changes.lock().await;
        let mut file = self.context.file()?;
        // An empty password keeps the saved one only for the same server and user, so it is
        // never sent anywhere else.
        if fields.password.is_empty()
            && let Some(old) = &file.database
            && (
                old.engine,
                &old.host,
                old.port(),
                &old.user,
                &old.contact_points,
            ) == (
                fields.engine,
                &fields.host,
                fields.port(),
                &fields.user,
                &fields.contact_points,
            )
        {
            fields.password.clone_from(&old.password);
        }
        self.test(fields.clone()).await?;
        let store = open_database(&DatabaseConfig::Fields(Box::new(fields.clone())), self.pool)
            .await
            .map_err(ApiError::DatabaseUnreachable)?;
        let events = database_events(actor, file.database.as_ref(), &fields);
        let moved = file.database.as_ref().and_then(described) != described(&fields);
        file.database = Some(fields);
        self.context.save(&file)?;
        // Entered in the history left behind and in the one used from now on. At the first
        // set-up there is no history before.
        // Not twice in the same history when the database stays.
        for event in events.iter().filter(|_| moved) {
            if let Err(error) = self.backend.add_audit(event).await {
                tracing::debug!(%error, "no previous history to enter the change in");
            }
        }
        self.backend.install(store);
        for event in events {
            // An identifier of its own: the two databases may still be one.
            let copy = AuditEvent::setting(actor, event.subject, event.old, event.new);
            audit(&self.backend, copy).await;
        }
        Ok(())
    }

    /// Saves settings; the accepted host names apply at once, the others at the next start.
    pub async fn change(&self, change: Change, actor: &Actor) -> Result<(), ApiError> {
        let _one = self.changes.lock().await;
        let changed = crate::settings::apply(&self.context, change)?;
        self.hosts.set(self.context.effective()?.allowed_hosts);
        for setting in changed {
            let event = AuditEvent::setting(actor, setting.name, setting.old, setting.new);
            audit(&self.backend, event).await;
        }
        Ok(())
    }
}
