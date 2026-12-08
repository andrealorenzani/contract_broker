// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The start without a command (a double click): the broker serves its interface over HTTPS on a
//! loopback address and opens the browser, with or without a database.

use std::{
    future::Future,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{TryRng, rngs::SysRng};
use time::OffsetDateTime;
use tokio::net::TcpListener;

use crate::{
    api::{self, AppState},
    app::AppError,
    config::RuntimeSettings,
    control::{Control, LAUNCH_PREFIX, open_database},
    retention,
    settings::{Context, SettingsError, Source, Sourced, write_private},
    store::{DatabaseStatus, Store, backend::Backend},
    transport::{self, HostNames, Limits, Mode, local_cert},
};

/// File in the settings folder that sends the browser to the set-up with its token.
pub const SETUP_PAGE: &str = "setup-open.html";

/// The set-up page on disk, readable by the operator only; removed when the broker stops.
struct SetupPage(PathBuf);

impl SetupPage {
    /// Writes the page next to the settings file. `url` holds the set-up token in its fragment
    /// and is made of an address, a fixed text and base64url characters only.
    fn write(settings: Option<&Path>, url: &str) -> Result<Self, AppError> {
        let folder = settings
            .and_then(Path::parent)
            .ok_or(SettingsError::NoPath)?;
        let path = std::path::absolute(folder.join(SETUP_PAGE))?;
        let page = format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n\
             <meta name=\"referrer\" content=\"no-referrer\">\n\
             <meta http-equiv=\"refresh\" content=\"0; url={url}\">\n\
             <title>Contract broker set-up</title>\n\
             <p><a href=\"{url}\">Set up the contract broker</a></p>\n"
        );
        write_private(&path, page.as_bytes())?;
        Ok(Self(path))
    }
}

impl Drop for SetupPage {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            tracing::warn!(%error, file = %self.0.display(), "cannot remove the set-up page");
        }
    }
}

/// Opens an address or a file in the user's browser.
pub trait Opener: Send + Sync {
    /// Opens `url`, an address or the path of a page.
    fn open(&self, url: &str) -> std::io::Result<()>;
}

/// The browser of the operating system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, url: &str) -> std::io::Result<()> {
        open::that_detached(url)
    }
}

/// Serves the interface until `shutdown` completes.
pub async fn run(
    context: Context,
    opener: &dyn Opener,
    out: &mut dyn Write,
    shutdown: impl Future<Output = ()> + Send,
) -> Result<(), AppError> {
    let mut effective = context.effective()?;
    let address = effective.listen.value;
    if !address.ip().is_loopback() {
        return Err(AppError::LauncherAddress(address));
    }
    let listener = TcpListener::bind(address)
        .await
        .map_err(|source| AppError::Bind { address, source })?;
    let address = listener.local_addr()?;

    // The pair of the settings when both paths are set, else the local certificate.
    if effective.tls_cert.is_none() && effective.tls_key.is_none() {
        let folder = context
            .path
            .as_deref()
            .and_then(Path::parent)
            .ok_or(SettingsError::NoPath)?
            .join("tls");
        let (certificate, key) = local_cert::ensure(&folder, OffsetDateTime::now_utc())?;
        let own = |value| {
            Some(Sourced {
                value,
                source: Source::Default,
            })
        };
        effective.tls_cert = own(certificate);
        effective.tls_key = own(key);
    }
    // One path alone is refused here with the words of `serve`.
    let (mode, certificates) =
        transport::prepare_reloadable(effective.certificate(), effective.key())?;
    let Mode::Tls(tls) = mode else {
        return Err(AppError::LauncherAddress(address));
    };
    if let Some(certificates) = &certificates {
        certificates.report_expiry(chrono::Utc::now());
    }

    let backend = match &effective.database {
        None => Backend::disconnected("no database is configured"),
        Some(database) => match open_database(&database.value, effective.pool()).await {
            Ok(store) => Backend::connected(store),
            Err(reason) => {
                tracing::warn!("{reason}");
                Backend::disconnected(reason)
            }
        },
    };
    let connected = matches!(backend.database_status(), DatabaseStatus::Connected(_));
    // It does nothing until set-up has connected a database.
    let _retention = retention::spawn(backend.clone());

    let mut bytes = [0_u8; 32];
    SysRng.try_fill_bytes(&mut bytes)?;
    let token = format!("{LAUNCH_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
    let settings = RuntimeSettings {
        listen: address.to_string(),
        ..RuntimeSettings::new(&effective)
    };
    let hosts = HostNames::new(effective.allowed_hosts.clone());
    let settings_file = context.path.clone();
    let control = Control::new(context, backend.clone(), effective.pool(), Some(&token))
        .listening_on(address)
        .with_hosts(hosts.clone())
        .with_certificates(certificates);
    let state = AppState {
        settings: Arc::new(settings),
        control: Some(Arc::new(control)),
        proxies: effective.trusted_proxies.clone().into(),
        ..AppState::new(backend, effective.body_limit.value)
    };
    let router = api::router(state, effective.timeout());

    // The token travels in the fragment, which browsers never send to a server. The opener is
    // a program whose arguments other users can see, so it is given a private file that holds
    // the address, never the token.
    let url = if connected {
        format!("https://{address}/")
    } else {
        format!("https://{address}/#setup={token}")
    };
    let setup = match connected {
        true => None,
        false => Some(SetupPage::write(settings_file.as_deref(), &url)?),
    };
    writeln!(
        out,
        "The broker runs at {url}\nThe browser warns once about its local certificate: accept it. \
         Close this window or press Ctrl-C to stop the broker."
    )?;
    out.flush()?;
    let target = setup
        .as_ref()
        .map_or_else(|| url.clone(), |page| page.0.display().to_string());
    if let Err(error) = opener.open(&target) {
        tracing::warn!(%error, "cannot open the browser: open the address above by hand");
    }
    transport::serve_with(
        listener,
        router,
        Mode::Launcher(tls),
        Limits::default(),
        hosts,
        shutdown,
    )
    .await?;
    Ok(())
}
