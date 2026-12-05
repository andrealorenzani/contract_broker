// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use super::*;

/// A folder of its own, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cb-set-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn context(&self) -> Context {
        Context {
            path: Some(self.0.join("settings.toml")),
            ..Context::default()
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn database() -> DatabaseSettings {
    DatabaseSettings {
        host: "db.internal".into(),
        port: 5433,
        name: "contracts".into(),
        user: "broker".into(),
        password: "s3cr@t/?#".into(),
    }
}

fn env(pairs: &[(&str, &str)]) -> Env {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

// covers: REQ-051, REQ-052
#[test]
fn flag_wins_over_environment_over_file_over_default() {
    let file = Settings {
        database: Some(database()),
        server: ServerSettings {
            listen: Some("127.0.0.1:9001".into()),
            body_limit: Some(100),
            pool_size: Some(3),
            request_timeout: None,
        },
        tls: TlsSettings::default(),
    };
    let mut context = Context::default();
    let effective = resolve(&context, &file).unwrap();
    assert_eq!(effective.listen.value.port(), 9001);
    assert_eq!(effective.listen.source, Source::File);
    assert_eq!(effective.request_timeout.source, Source::Default);
    assert_eq!(effective.timeout(), Duration::from_secs(60));
    assert_eq!(effective.database.as_ref().unwrap().source, Source::File);

    context.env = env(&[
        ("CONTRACTBROKER_LISTEN", "127.0.0.1:9002"),
        ("CONTRACTBROKER_BODY_LIMIT", "200"),
        ("CONTRACTBROKER_POOL_SIZE", ""),
        (DATABASE_URL_ENV, "postgres://e:p@envhost/envdb"),
    ]);
    let effective = resolve(&context, &file).unwrap();
    assert_eq!(effective.listen.value.port(), 9002);
    assert_eq!(effective.body_limit.value, 200);
    assert_eq!(effective.body_limit.source, Source::Environment);
    assert_eq!(effective.pool().max_connections, 3, "empty is unset");
    let info = effective.database.unwrap().value.info().unwrap();
    assert_eq!((info.host.as_str(), info.user.as_str()), ("envhost", "e"));
    assert!(context.check_database_editable().is_err());

    context.flags.listen = Some("127.0.0.1:9003".parse().unwrap());
    context.database_url = Some(DatabaseUrl("postgres://f:p@flaghost/db".into()));
    let effective = resolve(&context, &file).unwrap();
    assert_eq!(effective.listen.value.port(), 9003);
    assert_eq!(effective.listen.source, Source::Flag);
    assert_eq!(effective.database.unwrap().source, Source::Flag);

    context.env = env(&[("CONTRACTBROKER_REQUEST_TIMEOUT", "soon")]);
    let error = resolve(&context, &file).unwrap_err().to_string();
    assert!(error.contains("CONTRACTBROKER_REQUEST_TIMEOUT") && !error.contains("soon"));
}

// covers: REQ-052
#[test]
fn the_file_is_private_atomic_and_never_shows_the_password() {
    let folder = Folder::new("save");
    let context = folder.context();
    let path = context.path.clone().unwrap();
    assert_eq!(load(&path).unwrap(), Settings::default());
    let settings = Settings {
        database: Some(database()),
        ..Settings::default()
    };
    context.save(&settings).unwrap();
    assert_eq!(load(&path).unwrap(), settings);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let effective = context.effective().unwrap();
    for shown in [
        effective.masked_view().to_string(),
        format!("{effective:?}"),
        format!("{settings:?}"),
    ] {
        assert!(!shown.contains("s3cr"), "{shown}");
    }
    assert_eq!(effective.masked_view()["database"]["passwordSet"], true);
    // A rename that fails leaves the target as it was and no temporary file behind.
    let blocked = folder.0.join("blocked");
    std::fs::create_dir_all(blocked.join("child")).unwrap();
    assert!(save_atomic(&blocked, &Settings::default()).is_err());
    assert!(blocked.join("child").is_dir());
    let names: Vec<String> = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        !names.iter().any(|name| name.ends_with(".tmp")),
        "{names:?}"
    );
    assert_eq!(load(&path).unwrap(), settings);
}

// covers: REQ-052
#[test]
fn a_broken_file_is_reported_by_line_and_left_alone() {
    let folder = Folder::new("broken");
    let path = folder.0.join("settings.toml");
    let text = "[server]\nlisten = \"127.0.0.1:1\"\npool_size = \"31337\"\n";
    std::fs::write(&path, text).unwrap();
    let error = load(&path).unwrap_err().to_string();
    assert!(error.contains("line 3"), "{error}");
    assert!(!error.contains("31337"), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

// covers: REQ-051
#[test]
fn changes_are_checked_before_they_are_saved() {
    let folder = Folder::new("apply");
    let mut context = folder.context();
    let change = |json: &str| serde_json::from_str::<Change>(json).unwrap();
    apply(
        &context,
        change(r#"{"body_limit": 5, "pool_size": 2, "listen": "127.0.0.1:9000"}"#),
    )
    .unwrap();
    for refused in [
        r#"{"listen": "0.0.0.0:80"}"#,
        r#"{"listen": "localhost:80"}"#,
        r#"{"pool_size": 0}"#,
        r#"{"body_limit": 0}"#,
        r#"{"request_timeout": 0}"#,
        r#"{"tls_certificate": "/nowhere.crt"}"#,
        r#"{"tls_certificate": "/nowhere.crt", "tls_key": "/nowhere.key"}"#,
    ] {
        assert!(apply(&context, change(refused)).is_err(), "{refused}");
    }
    let saved = context.file().unwrap().server;
    assert_eq!(saved.body_limit, Some(5));
    assert_eq!(saved.listen.as_deref(), Some("127.0.0.1:9000"));
    apply(&context, change(r#"{"body_limit": null}"#)).unwrap();
    assert_eq!(context.file().unwrap().server.body_limit, None);
    assert_eq!(context.file().unwrap().server.pool_size, Some(2));
    // A value given by the environment cannot be changed.
    context.env = env(&[("CONTRACTBROKER_POOL_SIZE", "7")]);
    let error = apply(&context, change(r#"{"pool_size": 3}"#)).unwrap_err();
    assert!(error.to_string().contains("environment"), "{error}");
    apply(&context, change(r#"{"request_timeout": 9}"#)).unwrap();
}

#[test]
fn database_fields_are_validated_and_keep_every_character() {
    database().validate().unwrap();
    for broken in [
        DatabaseSettings {
            host: String::new(),
            ..database()
        },
        DatabaseSettings {
            user: "a\nb".into(),
            ..database()
        },
        DatabaseSettings {
            port: 0,
            ..database()
        },
        DatabaseSettings {
            password: "x".repeat(2000),
            ..database()
        },
    ] {
        assert!(broken.validate().is_err(), "{broken:?}");
    }
    let info = DatabaseConfig::Fields(database()).info().unwrap();
    assert_eq!((info.host.as_str(), info.port), ("db.internal", 5433));
    assert_eq!(info.name.as_deref(), Some("contracts"));
    let flag = Path::new("/x/y.toml");
    assert_eq!(settings_path(Some(flag), &Env::new()).unwrap(), flag);
    let set = env(&[(SETTINGS_ENV, "/e.toml")]);
    assert_eq!(settings_path(None, &set).unwrap(), Path::new("/e.toml"));
}
