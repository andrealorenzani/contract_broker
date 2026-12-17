# Changelog

Changes since the last release, newest first. Each entry: version and date-time. On release the entries become `releases/<version> - <name>/RELEASE_NOTES.md` and this file is cleaned.

## 2.1.0 — 2026-12-17 18:29 +0000
- Changed: contract rules (REQ-207 to REQ-210): a consumer of a provider with no definition gets a WARNING, not a failed test; a consumer may omit optional data but must send mandatory data; a provider may drop the data nobody sends or expects; the annotation library flags EXPECTED data on the consumer and the provider side, and standard annotations such as `@NotNull` count as mandatory.
- Changed: certificates (REQ-212 to REQ-214): the HTTPS listener sends the whole chain of authorities, so browsers and AI clients accept the certificate; the certificate form takes optional data as well as mandatory data; a certificate, its key and its chain can be uploaded.
- Changed: web pages (REQ-215 to REQ-217): the team page is a tree of teams, microservices, APIs and endpoints, and each endpoint lists the microservices that call it; the API page is a table of all the APIs with team, microservice, callers and the time of the last change; the map is unchanged.
- Changed (breaking): the contract plugins (Maven, Gradle and Flutter Gradle, REQ-218) are off by default, with one switch `contractbroker.skip`, `true` by default. A build that relied on the 2.0.x default checks nothing until it sets the switch to `false`: `-Dcontractbroker.skip=false` (Maven), `-Pcontractbroker.skip=false` (Gradle), `contractBroker { skip = false }` and `contractBrokerFlutter { skip = false }`.
- Changed (architecture): ADR-261 to ADR-273 record these decisions in `docs/architecture-verification.md`, `docs/architecture-navigation.md`, `docs/architecture-certificate.md` and `docs/architecture-plugin.md`; the API changed time is computed when the page is read (ADR-269 foresees a stored table, see the roadmap).
- Added: the guides of the advanced usage, linked from the README chapter `Usage - Advanced topics` (REQ-219 to REQ-223): `docs/usage-local-stack.md` with a Docker Compose stack in `deploy/local-stack` (broker, latest MySQL with TLS from the same authority, certificates made on first start; not yet run end to end), `docs/usage-ci-release.md` (the contract plugins run only on the release branch, with the switch and CI examples), `docs/usage-mcp.md` (the MCP operations and their token rules) and `docs/usage-api.md` (the REST routes of the broker).
- Added: the verification rules and the list of standard annotations (`@NotNull` and the other standard not-null annotations) in `docs/usage-decoration.md` (REQ-211).
- Fixed: the `Endpoint list` button of the service reference opens the endpoint list of the service, `/teams?service=<name>#service-<name>`, instead of `/api?service=`, which no longer filtered the API table.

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
