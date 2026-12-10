# Architecture: Flutter apps (2.0.1, planned)

Business rules: [mobile apps](business-mobile.md). The Gradle plugin and the Android build may ship in a later version than the command line (see the release notes).

## Components

- **Annotation package** `contract_broker_annotations` (Dart, `dart/contract_broker_annotations/`): the `@ContractProvider('service')` annotation. It has no dependency and no code that runs; the release build of an app contains nothing of it. Licence BSD-3-Clause, so an app of any licence may depend on it; the other packages are GPL-3.0-only.
- **Command line package** `contract_broker_flutter` (Dart, `dart/contract_broker_flutter/`): checks that the project is Flutter, reads the Dart code, publishes the app's connections, and checks the app's calls against the services it calls.
- **Gradle plugin** (Java, `java/contract-flutter-gradle-plugin`, with its marker): runs the command line from the Android build. It holds no Dart logic.
- **Example** `example/flutter-app/`: calls the Spring Boot example producer with the `http` and `dio` packages.
- **Broker**: no new endpoint and no new table. An app is stored as a service with clients only.

## How a check works

1. **Publish** (after a build, or by hand): the command line reads `pubspec.yaml` and `lib/`, builds the app's connections (the same wire format as the Java plugin, `schemaVersion` 1) and sends them to the broker under the app's name and the version of `pubspec.yaml` without the `+build` part. A second publish of the same version replaces the first.
2. **Service build**: the Java plugin of the service reads the connections of its consumers, apps included, and fails the build on a breaking change, as for Java consumers.
3. **App build**: the command line reads the services the app calls from the broker, compares each call with the service's definition, and reports the result as a verification run of the app. The modes are `fail` (default), `warn` and `ignore`.
4. No check runs on a phone, and no phone contacts the broker.

## Static reading of the Dart code

- The code is read with the Dart analyser (static types), never run. Generated code in `lib/` (for example `*.g.dart`) is read as it is.
- Calls: `get`, `post`, `put`, `patch`, `delete`, `head`, `request` and `send` of the `http` and `dio` clients. The URL is a string literal, a constant of the same library or an interpolation of parameters.
- The provider of a call is the `@ContractProvider` on the method or on the class that makes it (the nearest one).
- Request bodies: the keys of the `toJson()` map of the class sent. Responses: the keys read in the `fromJson` factory of the class the response is decoded into.
- Anything the reader cannot resolve (a URL built at run time from a remote setting, a body built with a dynamic map) is listed as unresolved and never guessed.

## Comparison rules

The app side compares a call with the service definition: method and path exist; the required parameters are sent; body fields are accepted and required ones are sent; each response field the app reads exists with a compatible type. The rules are the same as the Java plugin's for these cases. Shared fixtures in `tests/fixtures/mobile/` are run by both, so the two cannot disagree silently.

## Decisions (2.0.1; ADR-243 to ADR-260 in the architecture notes)

- Flutter only; Android and iOS apps analysed from the Dart code; Gradle for Android; the command line for both platforms.
- Apps are broker services with clients only (no schema change in six database engines).
- Checks are static and run on a developer machine or in CI.
- The token comes from the environment only (`CONTRACT_BROKER_TOKEN`); the configuration file `contract_broker.yaml` holds the broker address, the service name, the environment, the mode and the branch, never the token.
- The Gradle plugin is a thin wrapper; the Flutter SDK's `dart` runs the command line.
- Plain HTTP only to `127.0.0.1`, as for the Java plugin.
- Licence (ADR-259): the annotation package `contract_broker_annotations` is BSD-3-Clause; the command line, the example and the Gradle plugin are GPL-3.0-only.

## Non-functional targets (assumptions, to measure)

- Static check of an app with 200 Dart files and 100 calls under 30 s, warm cache.
- One publish under 5 s on the network; three retries with back-off; 10 s request timeout.
- The release build of the example is the same size with and without the annotation, and holds no contract text.

## Security

- The token is never printed, logged, written to a file, or passed to the app build (no `--dart-define`).
- The reader reads only the project folder; it does not follow links out of it.
- The packages are pinned (`pubspec.lock`) and checked by osv-scanner in CI.
- The published connections carry field names of the responses an app reads, not data values.

## Dependencies (versions on pub.dev, 2026-12-10; to pin at development)

- Annotation package: no dependency.
- Command line: `analyzer` 14.7.0, `http` 1.6.0, `args`, `yaml` (BSD-3-Clause; `args` and `yaml` are the Dart team's packages).
- Development: `test`, `lints`, `coverage` 1.16.2 (BSD-3-Clause).
- Example: `dio` 5.11.1 (MIT), `http` 1.6.0.
- Java: no new library; the Gradle API (compile-only) and TestKit are already in use.
- CI actions are pinned by commit (Dart SDK, Flutter SDK, osv-scanner).

## Tests

- Annotation: the `const` value, no import but the SDK, the release-build check (`dart compile exe` of a sample; the contract text is not in the binary).
- Command line: project check, configuration, analysis forms and unresolved cases, publish against a local mock server, the comparison fixtures.
- Broker: the app's service in the consumer list, the map and the service list (Rust tests).
- Gradle plugin: task order and command line with a stub `dart` (Part B).
- Coverage: `scripts/dart-coverage.sh --fail-under 85`.
- Development machine: Dart SDK 3.14.3 in `$HOME/dart-sdk/3.14.3/` (official archive, SHA-256 checked, ADR-260); no Flutter SDK, so the Android build runs in CI only (ADR-253).

## Limits (2.0.1)

- Web and desktop Flutter targets are refused with a message; iOS is analysed but not built in CI.
- Only the forms listed above are read; other forms are unresolved.
- Packages outside `http` and `dio` are not read.
- The first real publication to pub.dev needs the owner's account; the Java artefacts are already on Maven Central (REQ-060).
