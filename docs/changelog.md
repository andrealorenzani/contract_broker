# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 2.0.1 — 2026-12-10 00:42 +0000
- Added: Flutter apps (REQ-196 to REQ-202, REQ-205): the Dart annotation package `contract_broker_annotations` (BSD-3-Clause), the Dart command line `contract_broker_flutter` (`verify`, `publish`, `scan`) that reads the `http` and `dio` calls of an Android or iOS app and checks them against the broker, and the Flutter Gradle plugin for the Android build (`name.andrealorenzani.contractbroker.flutter`, not yet tried on a real Flutter app build). Mobile apps appear on the interaction map and on the service page as consumers. The example Flutter app (REQ-206) is planned.
- Added: the README splash picture at the start of the introduction (REQ-204, `assets/images/splash_readme.png`).
- Changed: the README Maven and Gradle snippets show 1.2.2, the latest version on Maven Central, which includes the Gradle plugin; the README and the documents no longer say that the Gradle plugin is missing from Maven Central (REQ-203).
- Fixed: the licence of the annotation packages in the business documents: only the Dart package `dart/contract_broker_annotations` is BSD-3-Clause; the Java `contract-annotations` module and everything else stay GPL-3.0-only.
- Fixed: the documents no longer say that the Maven Central publishing job has never run or that its set-up is pending (the job has run and 1.2.2 is on Maven Central); the remaining statements of the architecture set-up are in the past tense.
- Workflow: a Dart part enters the workflow: `scripts/dart-check.sh` and `scripts/dart-coverage.sh --fail-under 85` are part of the final gate, feature coverage counts Dart tests, the version script covers the Dart packages, and the memory limit covers `dart`.
- Added: architecture of the Flutter apps (`docs/architecture-mobile.md`, ADR-243 to ADR-260) and of the README splash picture (`docs/architecture-splash.md`).

## 2.0.0 — 2026-12-09 23:58 +0000
- Version 2.0.0 opened after release 1.2.2 "production-ready UI and functionalities". New README poem. Project page regenerated for release 1.2.2.
- Changed: the README Maven and Gradle snippets show the latest version published on Maven Central, and the README says that `mvn install -f java` installs the latest version locally.
- Fixed: the publication to Maven Central uses the mirror and the download retries of the other build jobs, so a rate limit (HTTP 429) no longer stops it as easily.
- Workflow: new rule for the versions shown in the README (`scripts/version.sh published`).
