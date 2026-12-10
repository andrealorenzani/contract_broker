// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The README and the usage documents: the HTTPS start steps in their order, the one line about
//! plain HTTP, and no `openssl` (the broker makes its own certificate).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The README, the usage documents and the examples' guide.
fn documents() -> Vec<(String, String)> {
    let mut files = vec!["README.md".to_owned(), "example/README.md".to_owned()];
    let mut usage: Vec<String> = std::fs::read_dir(root().join("docs"))
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with("usage") && name.ends_with(".md"))
        .map(|name| format!("docs/{name}"))
        .collect();
    usage.sort();
    files.extend(usage);
    files
        .into_iter()
        .map(|file| {
            let text = read(&file);
            (file, text)
        })
        .collect()
}

/// The part of the README between `## Usage` and the next heading.
fn usage_section() -> String {
    let readme = read("README.md");
    let start = readme.find("\n## Usage\n").expect("a Usage section");
    let rest = &readme[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    rest[..end].to_owned()
}

// covers: REQ-148
#[test]
fn the_readme_steps_start_over_https_in_the_order_of_the_requirement() {
    let usage = usage_section();
    // Each step is found after the one before it.
    let steps = [
        ("MySQL with Docker", "docker run"),
        ("the local certificates", "contract_broker certificate"),
        ("the broker over HTTPS", "contract_broker serve --tls-cert"),
        ("sign-in", "https://127.0.0.1:8080/login"),
        ("a team", "admin team add"),
        ("its token", "admin token issue"),
        ("the plugin with https", "<brokerUrl>https://"),
        ("the CA file", "local-tls/ca.crt</caCertificate>"),
        ("the decoration", "@ContractProvider"),
        ("the build", "mvn install"),
    ];
    let mut at = 0;
    for (name, marker) in steps {
        let found = usage[at..]
            .find(marker)
            .unwrap_or_else(|| panic!("step '{name}' ({marker}) is missing or out of order"));
        at += found + marker.len();
    }
    // The steps are numbered in one list and no step starts the broker in plain HTTP.
    for number in 1..=8 {
        assert!(usage.contains(&format!("\n{number}. **")), "step {number}");
    }
    assert!(!usage.contains("plain HTTP on `127.0.0.1:8080`"));
    assert!(!usage.contains("<brokerUrl>http://"));
    assert!(!usage.contains("(plain HTTP"));
}

// covers: REQ-123, REQ-148
#[test]
fn one_line_states_that_plain_http_is_accepted_only_to_127_0_0_1() {
    let readme = read("README.md");
    let lines: Vec<&str> = readme
        .lines()
        .filter(|line| line.contains("Plain HTTP is accepted only to `127.0.0.1`"))
        .collect();
    assert!(!lines.is_empty(), "the README states the local exception");
    let broker = read("docs/usage-broker.md");
    for needed in [
        "contract_broker certificate",
        "`127.0.0.1` only",
        "stop the start with a message",
        "closed before any HTTP is read",
    ] {
        assert!(broker.contains(needed), "docs/usage-broker.md: {needed}");
    }
    let plugin = read("docs/usage-plugin.md");
    for needed in [
        "caCertificate",
        "`https://`",
        "`http://127.0.0.1`",
        "allowInsecureHttp",
    ] {
        assert!(plugin.contains(needed), "docs/usage-plugin.md: {needed}");
    }
}

// covers: REQ-123, REQ-148
#[test]
fn no_document_asks_for_openssl_and_none_names_a_plain_url_of_another_host() {
    for (file, text) in documents() {
        assert!(
            !text.to_lowercase().contains("openssl"),
            "{file} names openssl"
        );
        for url in text.split("http://").skip(1) {
            let host = url
                .split(['/', ' ', '`', '<', ')', '"', '\'', '\n'])
                .next()
                .unwrap_or_default();
            let allowed = host.starts_with("127.0.0.1")
                || host.is_empty()
                || host.starts_with("...")
                // Text about code that is analysed (the examples' own services) and addresses
                // written as examples of what is refused.
                || ["localhost", "[::1]", "orders", "broker", "10.0.0.5"]
                    .iter()
                    .any(|name| host.starts_with(name));
            assert!(allowed, "{file}: plain URL to {host}");
        }
    }
    assert!(Path::new(&root().join("docs/usage.md")).is_file());
}

// covers: REQ-203
#[test]
fn no_document_says_that_the_java_artefacts_are_missing_from_maven_central() {
    // The requirements and the changelog record the correction, so they quote the old words.
    let mut files = vec!["README.md".to_owned(), "github_page/index.html".to_owned()];
    files.extend(
        std::fs::read_dir(root().join("docs"))
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.ends_with(".md"))
            .filter(|name| !name.starts_with("business") && name != "changelog.md")
            .map(|name| format!("docs/{name}")),
    );
    for file in &files {
        let text = read(file)
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for statement in [
            "not on maven central",
            "not yet on maven central",
            "not yet published to maven central",
            "not published to maven central yet",
            "missing from maven central",
            "central has only an older version",
        ] {
            assert!(!text.contains(statement), "{file} says '{statement}'");
        }
    }
    assert!(read("README.md").contains("The Gradle plugin is on Maven Central"));
}

// covers: REQ-204
#[test]
fn the_readme_introduction_starts_with_the_splash_picture_floated_right() {
    let readme = read("README.md");
    let start = readme
        .find("\n## What the project is\n\n")
        .expect("the introduction")
        + "\n## What the project is\n\n".len();
    let first = readme[start..].lines().next().unwrap();
    let tag = &first[..=first.find('>').expect("a picture")];
    assert!(
        tag.starts_with("<img src=\"assets/images/splash_readme.png\""),
        "{first}"
    );
    assert!(tag.contains("align=\"right\""), "{tag}");
    assert!(tag.contains("width=\"180\""), "{tag}");
    // The text runs beside it: it follows on the same line.
    assert!(first.len() > tag.len(), "{first}");
    // No other picture of the README comes before it, the status badges aside.
    assert!(!readme[..start].contains("<img"));
    // The copy is the splash picture at a smaller size, not another file.
    let size = |path: &str| {
        let bytes = std::fs::read(root().join(path)).unwrap();
        assert_eq!(&bytes[1..4], b"PNG", "{path}");
        let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
        (number(16), number(20))
    };
    let (width, height) = size("assets/images/splash_readme.png");
    let (full_width, full_height) = size("assets/images/splash_screen.png");
    assert_eq!(width, 360);
    assert!((height * full_width).abs_diff(width * full_height) <= full_width);
}
