// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Whether a private key file can be read by other accounts of the system the broker runs on.
//!
//! On Unix the mode must give nothing to the group and to others. Inside a container the mode
//! bits of a bind mount may not be those of the host (Docker Desktop shows a file of another
//! owner as readable by all): there, a file owned by another account is reported and not refused,
//! and the operator keeps it private on the host. On Windows the access list is read.

use std::path::Path;

use super::{TransportError, unreadable};

/// What the mode and the owner of a key file say.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Private,
    /// Looks readable by others, which cannot be judged from inside this container.
    NotDecisive,
    Exposed,
}

/// The files that a container engine puts in its containers.
#[cfg(unix)]
const CONTAINER_MARKS: [&str; 2] = ["/.dockerenv", "/run/.containerenv"];

#[cfg(unix)]
fn in_container(exists: impl Fn(&Path) -> bool) -> bool {
    CONTAINER_MARKS.iter().any(|mark| exists(Path::new(mark)))
}

#[cfg(unix)]
fn judge(mode: u32, owner: u32, process: Option<u32>, container: bool) -> Verdict {
    if mode & 0o077 == 0 {
        Verdict::Private
    } else if container && process.is_some_and(|process| process != owner) {
        Verdict::NotDecisive
    } else {
        Verdict::Exposed
    }
}

#[cfg(unix)]
pub(super) fn check_private(path: &Path) -> Result<(), TransportError> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let metadata = std::fs::metadata(path).map_err(unreadable(path))?;
    // The owner of the entry of this process is the account it runs as.
    let process = std::fs::metadata("/proc/self").ok().map(|own| own.uid());
    match judge(
        metadata.permissions().mode(),
        metadata.uid(),
        process,
        in_container(Path::exists),
    ) {
        Verdict::Private => Ok(()),
        Verdict::NotDecisive => {
            tracing::warn!(
                file = %path.display(),
                "the permissions of the TLS key cannot be judged on this container mount: keep \
                 the file readable by its owner only on the host, and mount it read-only"
            );
            Ok(())
        }
        Verdict::Exposed => Err(TransportError::ExposedKey(path.to_owned())),
    }
}

#[cfg(windows)]
pub(super) fn check_private(path: &Path) -> Result<(), TransportError> {
    if super::windows_acl::readable_by_others(path).map_err(unreadable(path))? {
        Err(TransportError::ExposedKey(path.to_owned()))
    } else {
        Ok(())
    }
}

#[cfg(not(any(unix, windows)))]
pub(super) fn check_private(_path: &Path) -> Result<(), TransportError> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    // covers: REQ-149
    #[test]
    fn the_mode_decides_on_the_host_and_not_on_a_container_mount_of_another_owner() {
        // On the host: the Unix rule, whoever owns the file.
        for (mode, verdict) in [
            (0o600, Verdict::Private),
            (0o400, Verdict::Private),
            (0o640, Verdict::Exposed),
            (0o604, Verdict::Exposed),
        ] {
            assert_eq!(judge(mode, 1000, Some(1000), false), verdict, "{mode:o}");
            assert_eq!(judge(mode, 0, Some(1000), false), verdict, "{mode:o}");
        }
        // In a container, a file of another account is not refused for its bits only.
        assert_eq!(judge(0o755, 0, Some(1000), true), Verdict::NotDecisive);
        // A file of the broker's own account that others can read is refused there too, as is
        // one whose process account is unknown.
        assert_eq!(judge(0o644, 1000, Some(1000), true), Verdict::Exposed);
        assert_eq!(judge(0o644, 0, None, true), Verdict::Exposed);
        assert!(in_container(|path| path == Path::new("/.dockerenv")));
        assert!(in_container(|path| path == Path::new("/run/.containerenv")));
        assert!(!in_container(|_| false));
    }
}
