// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The splash screen: what is new in this version, shown once per browser for each version. The
//! picture, the script and the list of changes are compiled into the binary.

#[cfg(test)]
mod changes;

/// The full version of the broker, for example `0.6.0`.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The picture, as delivered: the text rectangle of the style sheet refers to its size.
pub(crate) const IMAGE: &[u8] = include_bytes!("../assets/images/splash_screen.png");

/// The script that opens the dialog once per version.
pub(crate) const SCRIPT: &str = include_str!("../static/splash.js");

include!(concat!(env!("OUT_DIR"), "/splash_changes.rs"));

/// The changes of this version since the previous one; empty for the first version.
pub(crate) fn changes() -> &'static [&'static str] {
    CHANGES
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(path: &str) -> Option<String> {
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).ok()
    }

    /// The release notes of this version, when a release holds them.
    fn notes() -> Option<String> {
        let releases = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("releases");
        std::fs::read_dir(releases)
            .ok()?
            .flatten()
            .find_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let (version, _) = name.split_once(" - ")?;
                (version == VERSION)
                    .then(|| std::fs::read_to_string(entry.path().join("RELEASE_NOTES.md")).ok())?
            })
    }

    // covers: REQ-132
    #[test]
    fn the_list_is_the_entry_of_this_version_in_the_changelog_or_the_release_notes() {
        let log = read("docs/changelog.md").expect("the changelog exists");
        let releases = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("releases");
        let other_releases = std::fs::read_dir(releases).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.split_once(" - ").is_some_and(|(v, _)| v != VERSION)
            })
        });
        let expected =
            changes::for_version(VERSION, notes().as_deref(), Some(&log), other_releases);
        assert_eq!(changes(), expected.as_slice());
        // A version above the first one must say what changed.
        if changes::versions(&log).iter().any(|v| v != VERSION) || other_releases {
            assert!(!changes().is_empty(), "no changes found for {VERSION}");
        }
    }

    // covers: REQ-132
    #[test]
    fn the_version_is_the_package_version_and_the_picture_is_the_delivered_file() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert_eq!(VERSION.split('.').count(), 3);
        let file = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/images/splash_screen.png"),
        )
        .unwrap();
        assert_eq!(IMAGE, file.as_slice());
        // The text rectangle refers to the picture as delivered: 1015 x 1511 pixels.
        assert_eq!(&IMAGE[16..24], &[0, 0, 3, 247, 0, 0, 5, 231]);
    }
}
