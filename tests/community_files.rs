// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The community documents GitHub shows to visitors (0.6.0).

use std::path::Path;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// True when the text holds something that looks like an e-mail address.
fn has_email(text: &str) -> bool {
    text.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '@');
        match w.split_once('@') {
            Some((local, domain)) => {
                !local.is_empty() && domain.contains('.') && !domain.starts_with('.')
            }
            None => false,
        }
    })
}

const ROOT: [&str; 4] = [
    "CODE_OF_CONDUCT.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "SUPPORT.md",
];
const GITHUB: [&str; 4] = [
    ".github/ISSUE_TEMPLATE/bug_report.yml",
    ".github/ISSUE_TEMPLATE/feature_request.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
    ".github/PULL_REQUEST_TEMPLATE.md",
];

// covers: REQ-124
#[test]
fn the_community_documents_and_templates_exist_with_their_headings() {
    for file in ROOT.iter().chain(GITHUB.iter()) {
        assert!(!read(file).trim().is_empty(), "{file} is empty");
    }
    assert!(read("CONTRIBUTING.md").starts_with("# Contributing"));
    assert!(read("SECURITY.md").starts_with("# Security policy"));
    assert!(read("SUPPORT.md").starts_with("# Getting help"));
    let config = read(".github/ISSUE_TEMPLATE/config.yml");
    assert!(config.contains("blank_issues_enabled: false"));
    assert!(config.contains("/security/advisories/new"));
    assert!(read(".github/ISSUE_TEMPLATE/bug_report.yml").contains("name: Bug report"));
    assert!(read(".github/ISSUE_TEMPLATE/feature_request.yml").contains("name: Feature request"));
    for file in ROOT.iter().chain(GITHUB.iter()) {
        assert!(!has_email(&read(file)), "{file} holds an e-mail address");
    }
}

// covers: REQ-124
#[test]
fn the_readme_links_to_the_root_documents() {
    let readme = read("README.md");
    for file in ROOT {
        assert!(readme.contains(file), "README does not link {file}");
    }
}

// covers: REQ-125
#[test]
fn the_code_of_conduct_is_the_covenant_with_its_attribution_and_a_private_contact() {
    let text = read("CODE_OF_CONDUCT.md");
    assert!(text.starts_with("# Contributor Covenant Code of Conduct"));
    assert!(text.contains("version 2.1"));
    assert!(text.contains("https://www.contributor-covenant.org/version/2/1/code_of_conduct.html"));
    assert!(text.contains("Mozilla's code of conduct enforcement ladder"));
    assert!(!text.contains("[INSERT CONTACT METHOD]"));
    assert!(text.contains("Report a vulnerability"));
    assert!(!has_email(&text));
}

// covers: REQ-126
#[test]
fn the_security_policy_names_private_reporting_and_the_supported_versions() {
    let text = read("SECURITY.md");
    assert!(text.contains("private vulnerability reporting"));
    assert!(text.contains("Do not open a public issue"));
    assert!(text.contains("latest release"));
    assert!(read("SUPPORT.md").contains("SECURITY.md"));
}

#[test]
fn the_email_check_finds_addresses_and_ignores_handles() {
    assert!(has_email("write to someone@example.org."));
    assert!(!has_email("the @name handle and a@b"));
}
