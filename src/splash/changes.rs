// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The list of changes of a version, read from the release notes or the changelog. This file is
//! compiled twice: by `build.rs`, which writes the list into the binary, and by the library tests,
//! which check that list against the documents. It uses only `std`.

/// The heading prefix of the entry of a version: `## 0.6.0 `.
fn is_entry_of(line: &str, version: &str) -> bool {
    line.strip_prefix("## ")
        .is_some_and(|rest| rest.split_whitespace().next() == Some(version))
}

/// The versions that have an entry in a changelog or in release notes.
pub fn versions(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("## "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// The top-level bullets of the entry of a version, in order, without the `### Quality` section.
pub fn bullets(text: &str, version: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut inside = false;
    let mut skipped = false;
    for line in text.lines() {
        if line.starts_with("## ") {
            inside = is_entry_of(line, version);
            skipped = false;
        } else if inside && line.starts_with("### ") {
            skipped = line.trim_end() == "### Quality";
        } else if inside
            && !skipped
            && let Some(bullet) = line.strip_prefix("- ")
            && !bullet.trim().is_empty()
        {
            found.push(bullet.trim_end().to_string());
        }
    }
    found
}

/// The changes to show for a version.
///
/// `notes` are the release notes of the version when they exist, `changelog` the changelog, and
/// `other_releases` whether the `releases/` directory holds a release of another version. The
/// first version has no earlier version and no list.
pub fn for_version(
    version: &str,
    notes: Option<&str>,
    changelog: Option<&str>,
    other_releases: bool,
) -> Vec<String> {
    let earlier = other_releases
        || [notes, changelog]
            .into_iter()
            .flatten()
            .flat_map(versions)
            .any(|other| other != version);
    if !earlier {
        return Vec::new();
    }
    notes
        .map(|text| bullets(text, version))
        .filter(|list| !list.is_empty())
        .or_else(|| changelog.map(|text| bullets(text, version)))
        .unwrap_or_default()
}

/// A Rust source file with the list as a constant.
pub fn source(list: &[String]) -> String {
    let mut text = String::from("/// The changes of this version, written by `build.rs`.\n");
    text.push_str("const CHANGES: &[&str] = &[\n");
    for item in list {
        // `Debug` writes a valid, escaped Rust string literal.
        text.push_str(&format!("    {item:?},\n"));
    }
    text.push_str("];\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "# Changelog\n\n## 0.2.0 — d\n### Added\n- one\n  - sub\n- two\n### Quality\n- q\n### Fixed\n- three\n\n## 0.1.0 — d\n### Added\n- old\n";

    #[test]
    fn the_bullets_skip_sub_bullets_and_the_quality_section() {
        assert_eq!(bullets(LOG, "0.2.0"), ["one", "two", "three"]);
        assert_eq!(bullets(LOG, "0.1.0"), ["old"]);
        assert!(bullets(LOG, "0.3.0").is_empty());
        assert_eq!(versions(LOG), ["0.2.0", "0.1.0"]);
    }

    #[test]
    fn the_first_version_has_no_list_and_the_notes_win_over_the_changelog() {
        assert!(for_version("0.1.0", None, Some("## 0.1.0 — d\n- a\n"), false).is_empty());
        assert_eq!(for_version("0.2.0", None, Some(LOG), false).len(), 3);
        let notes = "## 0.2.0 — d\n- from notes\n";
        assert_eq!(
            for_version("0.2.0", Some(notes), Some(LOG), false),
            ["from notes"]
        );
        // Notes without the version fall back to the changelog.
        assert_eq!(
            for_version("0.2.0", Some("## 0.1.0 — d\n- x\n"), Some(LOG), false).len(),
            3
        );
        // An earlier release kept under releases/ is enough.
        assert_eq!(
            for_version("0.2.0", None, Some("## 0.2.0 — d\n- a\n"), true),
            ["a"]
        );
        assert!(for_version("0.2.0", None, None, true).is_empty());
    }

    #[test]
    fn the_source_escapes_the_text() {
        let text = source(&["say \"hi\"\\".to_string()]);
        assert!(text.contains(r#""say \"hi\"\\","#), "{text}");
    }
}
