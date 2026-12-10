# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 2.0.0 — 2026-12-09 23:58 +0000
- Version 2.0.0 opened after release 1.2.2 "production-ready UI and functionalities". New README poem. Project page regenerated for release 1.2.2.
- Changed: the README Maven and Gradle snippets show the latest version published on Maven Central, and the README says that `mvn install -f java` installs the latest version locally.
- Fixed: the publication to Maven Central uses the mirror and the download retries of the other build jobs, so a rate limit (HTTP 429) no longer stops it as easily.
- Workflow: new rule for the versions shown in the README (`scripts/version.sh published`).
