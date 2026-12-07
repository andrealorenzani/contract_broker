// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use super::*;
use crate::model::Engine;
use crate::{config::Cli, settings::DATABASE_ALLOW_UNENCRYPTED_ENV};
use clap::Parser as _;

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
            database_allow_unencrypted: false,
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
        port: Some(5433),
        name: "contracts".into(),
        user: "broker".into(),
        password: "s3cr@t/?#".into(),
        ..DatabaseSettings::default()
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
            http_listen: Some("0.0.0.0:9100".into()),
            listen: Some("127.0.0.1:9001".into()),
            body_limit: Some(100),
            pool_size: Some(3),
            request_timeout: None,
            allowed_hosts: None,
            trusted_proxies: None,
        },
        tls: TlsSettings::default(),
    };
    let mut context = Context::default();
    let effective = resolve(&context, &file).unwrap();
    assert_eq!(effective.listen.value.port(), 9001);
    assert_eq!(effective.listen.source, Source::File);
    let http = effective.http_listen.as_ref().unwrap();
    assert_eq!((http.value.port(), http.source), (9100, Source::File));
    let from_env = Context {
        env: env(&[("CONTRACTBROKER_HTTP_LISTEN", "127.0.0.1:9200")]),
        ..Context::default()
    };
    let http = resolve(&from_env, &file).unwrap().http_listen.unwrap();
    assert_eq!(
        (http.value.port(), http.source),
        (9200, Source::Environment)
    );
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

// covers: REQ-062, REQ-071
#[test]
fn the_unencrypted_opt_out_of_an_address_is_explicit() {
    let url = "postgres://u:p@db.example/b";
    let mut context = Folder::new("opt-out").context();
    let database = |context: &Context| {
        resolve(context, &Settings::default()).map(|effective| effective.database.unwrap().value)
    };
    for off in [None, Some("false"), Some("")] {
        let mut variables = vec![(DATABASE_URL_ENV, url)];
        variables.extend(off.map(|value| (DATABASE_ALLOW_UNENCRYPTED_ENV, value)));
        context.env = env(&variables);
        assert!(matches!(
            database(&context).unwrap(),
            DatabaseConfig::Url(_)
        ));
    }
    context.env = env(&[
        (DATABASE_URL_ENV, url),
        (DATABASE_ALLOW_UNENCRYPTED_ENV, "true"),
    ]);
    assert!(matches!(
        database(&context).unwrap(),
        DatabaseConfig::UnencryptedUrl(_)
    ));
    context.env = env(&[(DATABASE_ALLOW_UNENCRYPTED_ENV, "yes")]);
    let error = database(&context).unwrap_err().to_string();
    assert!(error.contains(DATABASE_ALLOW_UNENCRYPTED_ENV), "{error}");

    // The flag of the command line reaches the settings.
    let cli = Cli::try_parse_from([
        "contract_broker",
        "serve",
        "--database-url",
        url,
        "--database-allow-unencrypted",
    ])
    .unwrap();
    let context = crate::app::context(&cli, env(&[]));
    assert!(matches!(
        database(&context).unwrap(),
        DatabaseConfig::UnencryptedUrl(_)
    ));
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
        r#"{"http_listen": "localhost:80"}"#,
        r#"{"http_listen": "127.0.0.1:9000"}"#,
        r#"{"http_listen": "0.0.0.0:9100"}"#,
        r#"{"http_listen": "[::1]:9100"}"#,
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

// covers: REQ-147
#[test]
fn the_pair_of_the_certificate_command_is_found_next_to_the_settings() {
    let folder = Folder::new("default-pair");
    let context = folder.context();
    let tls = context
        .path
        .as_deref()
        .unwrap()
        .parent()
        .unwrap()
        .join("tls");
    let pair = || {
        let mut effective = context.effective().unwrap();
        context.use_default_pair(&mut effective);
        (effective.tls_cert, effective.tls_key)
    };
    assert_eq!(pair(), (None, None), "no files, no pair");
    std::fs::create_dir_all(&tls).unwrap();
    std::fs::write(tls.join("broker.crt"), "x").unwrap();
    assert_eq!(pair(), (None, None), "a certificate alone is no pair");
    std::fs::write(tls.join("broker.key"), "x").unwrap();
    let (certificate, key) = pair();
    let certificate = certificate.unwrap();
    assert_eq!(certificate.source, Source::Default);
    assert_eq!(certificate.value, tls.join("broker.crt"));
    assert_eq!(key.unwrap().value, tls.join("broker.key"));
    // What is set explicitly wins.
    let mut explicit = Context {
        env: env(&[("CONTRACTBROKER_TLS_CERT", "/other.crt")]),
        ..context
    };
    let mut effective = explicit.effective().unwrap();
    explicit.use_default_pair(&mut effective);
    assert_eq!(effective.tls_cert.unwrap().source, Source::Environment);
    assert!(effective.tls_key.is_none());
    // Without a place for the settings there is no default pair.
    explicit.path = None;
    explicit.env.clear();
    let mut effective = explicit.effective().unwrap();
    explicit.use_default_pair(&mut effective);
    assert!(effective.tls_cert.is_none());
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
            port: Some(0),
            ..database()
        },
        DatabaseSettings {
            password: "x".repeat(2000),
            ..database()
        },
    ] {
        assert!(broken.validate().is_err(), "{broken:?}");
    }
    let info = DatabaseConfig::Fields(Box::new(database())).info().unwrap();
    assert_eq!((info.host.as_str(), info.port), ("db.internal", 5433));
    assert_eq!(info.name.as_deref(), Some("contracts"));
    let flag = Path::new("/x/y.toml");
    assert_eq!(settings_path(Some(flag), &Env::new()).unwrap(), flag);
    let set = env(&[(SETTINGS_ENV, "/e.toml")]);
    assert_eq!(settings_path(None, &set).unwrap(), Path::new("/e.toml"));
}

// covers: REQ-047, REQ-051, REQ-062
#[test]
fn the_file_keeps_one_table_per_engine_and_reads_the_old_form() {
    let folder = Folder::new("engines");
    let path = folder.0.join("settings.toml");
    // The form of 0.2.0.
    std::fs::write(
        &path,
        "[database]\nhost = \"db\"\nport = 5433\nname = \"contracts\"\nuser = \"u\"\npassword = \"p\"\n",
    )
    .unwrap();
    let old = load(&path).unwrap().database.unwrap();
    assert_eq!((old.engine, old.port()), (Engine::Postgres, 5433));
    save_atomic(&path, &load(&path).unwrap()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("engine = \"postgres\""), "{text}");
    assert!(text.contains("[database.postgres]"), "{text}");
    assert_eq!(load(&path).unwrap().database.unwrap(), old);

    for engine in Engine::ALL {
        let settings = Settings {
            database: Some(DatabaseSettings {
                engine,
                name: "contracts".into(),
                file: "/data/b.db".into(),
                region: "eu-west-1".into(),
                contact_points: "localhost:9042".into(),
                allow_unencrypted: true,
                ..DatabaseSettings::default()
            }),
            ..Settings::default()
        };
        save_atomic(&path, &settings).unwrap();
        assert_eq!(load(&path).unwrap(), settings, "{engine}");
    }
    let memory = Settings {
        database: Some(DatabaseSettings {
            engine: Engine::Memory,
            ..DatabaseSettings::default()
        }),
        ..Settings::default()
    };
    save_atomic(&path, &memory).unwrap();
    assert_eq!(load(&path).unwrap(), memory);
    for broken in [
        "[database]\nengine = \"oracle\"\n",
        "[database]\nengine = \"redis\"\n[database.mysql]\nhost = \"h\"\n",
        "[database]\nengine = \"dynamodb\"\n[database.dynamodb]\nsecret_access_key = \"k\"\n",
    ] {
        std::fs::write(&path, broken).unwrap();
        assert!(load(&path).is_err(), "{broken}");
    }
}

// covers: REQ-062, REQ-063, REQ-064, REQ-071
#[test]
fn each_engine_asks_for_its_own_fields_and_refuses_a_plain_remote_connection() {
    let of = |json: serde_json::Value| serde_json::from_value::<DatabaseSettings>(json).unwrap();
    for good in [
        serde_json::json!({"host": "db", "name": "b", "user": "u"}),
        serde_json::json!({"engine": "mysql", "host": "db", "name": "b", "user": "u"}),
        serde_json::json!({"engine": "sqlite", "file": "/data/broker.db"}),
        serde_json::json!({"engine": "redis", "host": "db", "name": "b"}),
        serde_json::json!({"engine": "cassandra", "contact_points": "a:9042, b:9042",
                           "name": "b", "user": "u", "replication_factor": 3,
                           "data_center": "dc-1"}),
        serde_json::json!({"engine": "dynamodb", "region": "eu-west-1", "name": "b",
                           "endpoint": "http://127.0.0.1:8000"}),
        serde_json::json!({"engine": "memory"}),
    ] {
        let settings = of(good.clone());
        settings
            .validate()
            .unwrap_or_else(|e| panic!("{good}: {e}"));
        assert_eq!(settings.info().engine, settings.engine);
    }
    for bad in [
        serde_json::json!({"host": "db", "name": "not a name", "user": "u"}),
        serde_json::json!({"engine": "mysql", "host": "db", "name": "b"}),
        serde_json::json!({"engine": "sqlite"}),
        serde_json::json!({"engine": "redis", "name": "b"}),
        serde_json::json!({"engine": "cassandra", "contact_points": "a", "name": "b"}),
        serde_json::json!({"engine": "cassandra", "name": "b"}),
        serde_json::json!({"engine": "cassandra", "contact_points": "a:1", "name": "b",
                           "data_center": "x'}"}),
        serde_json::json!({"engine": "cassandra", "contact_points": "a:1", "name": "b",
                           "replication_factor": 0}),
        serde_json::json!({"engine": "dynamodb", "name": "b"}),
        serde_json::json!({"engine": "dynamodb", "region": "eu-west-1", "name": "b",
                           "endpoint": "http://db.example:8000"}),
    ] {
        assert!(of(bad.clone()).validate().is_err(), "{bad}");
    }
    // The broker takes no cloud secret.
    for field in ["access_key_id", "secret_access_key"] {
        let sent = serde_json::json!({"engine": "dynamodb", field: "x"});
        assert!(serde_json::from_value::<DatabaseSettings>(sent).is_err());
    }
    for (host, tls) in [
        ("db.internal", true),
        ("127.0.0.1", false),
        ("::1", false),
        ("localhost", false),
        ("10.0.0.1", true),
    ] {
        let mut settings = of(serde_json::json!({"host": host}));
        assert_eq!(settings.requires_tls(), tls, "{host}");
        settings.allow_unencrypted = true;
        assert!(!settings.requires_tls());
    }
    for (url, engine, host, port) in [
        ("mysql://u:p@my:3307/b", Engine::Mysql, "my", 3307),
        ("sqlite:///data/b.db", Engine::Sqlite, "", 0),
        ("redis://u:p@cache/0", Engine::Redis, "cache", 6379),
        ("rediss://cache:6380", Engine::Redis, "cache", 6380),
    ] {
        let config = DatabaseConfig::Url(DatabaseUrl(url.into()));
        let info = config.info().unwrap();
        assert_eq!(
            (info.engine, info.host.as_str(), info.port),
            (engine, host, port)
        );
        assert!(!format!("{info:?}{config:?}").contains(":p@"));
    }
    for url in ["cassandra://x", "nonsense", "sqlite::memory:", "redis://:x"] {
        assert_eq!(
            DatabaseConfig::Url(DatabaseUrl(url.into())).info(),
            None,
            "{url}"
        );
    }
}

// covers: REQ-156
#[test]
fn the_trusted_proxies_are_checked_saved_and_used_at_the_next_start() {
    let folder = std::env::temp_dir().join(format!("cb-proxies-{}", std::process::id()));
    let context = Context {
        path: Some(folder.join("settings.toml")),
        ..Context::default()
    };
    assert!(
        context.effective().unwrap().trusted_proxies.is_empty(),
        "empty by default"
    );
    let change = |list: &str| {
        let change: StartupChange =
            serde_json::from_value(serde_json::json!({"trusted_proxies": list})).unwrap();
        apply(&context, change.into())
    };
    assert!(change("10.0.0.0/8").is_err());
    assert!(!folder.join("settings.toml").exists(), "nothing saved");
    let changed = change("10.0.0.1, 10.0.0.2").unwrap();
    assert_eq!(changed[0].name, "trusted_proxies");
    let effective = context.effective().unwrap();
    assert_eq!(effective.trusted_proxies.len(), 2);
    let view = effective.masked_view();
    assert_eq!(view["trusted_proxies"]["value"], "10.0.0.1, 10.0.0.2");
    change(" ").unwrap();
    assert!(context.effective().unwrap().trusted_proxies.is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}

// covers: REQ-044, REQ-045, REQ-123, REQ-145
#[test]
fn the_plain_listener_is_off_until_the_operator_switches_it_on() {
    let off = resolve(&Context::default(), &Settings::default()).unwrap();
    assert!(off.http_listen.is_none(), "off by default");
    let cli = Cli::try_parse_from(["contract_broker", "serve"]).unwrap();
    assert!(
        crate::app::context(&cli, Env::default())
            .flags
            .http_listen
            .is_none()
    );
    let on = Context {
        env: env(&[("CONTRACTBROKER_HTTP_LISTEN", "127.0.0.1:8081")]),
        ..Context::default()
    };
    let http = resolve(&on, &Settings::default())
        .unwrap()
        .http_listen
        .unwrap();
    transport::check_plain_address(http.value).unwrap();
    assert!(transport::check_plain_address("0.0.0.0:8081".parse().unwrap()).is_err());
}
