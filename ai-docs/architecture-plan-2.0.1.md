# Architecture plan 2.0.1 (owner: architect; archived in the 2.0.1 release snapshot)

Feature: contract testing for Flutter apps (Android and iOS), a Dart library and a build-tool plugin; REQ-196 to REQ-206 of `docs/business-mobile.md`; REQ-203 (Maven Central wording) and REQ-204 (splash picture in the README) of `docs/business-distribution.md` and `docs/business-splash.md`. Decisions: ADR-243 to ADR-260 in `ai-docs/architecture-adr.md`.

## 1. Fit of 2.0.1 (architect's verdict)

The whole list does not fit one development comfortably. Estimated work: a Dart static analyser for calls, paths, bodies and response reads (the largest part), a Dart CLI with publish and two checks, a port of the comparison rules with shared fixtures, a Gradle plugin with its tests, an example Flutter app, three CI jobs, and the wording and README changes. The Flutter SDK is not installed here, so the Android part can be built and tested only in CI.

Decided split (TECHNICAL; the command decides the final cut, MINOR):
- **Part A, must be in 2.0.1**: REQ-196, REQ-198, REQ-199 (both halves through the CLI and the existing Java verify), REQ-200, REQ-201, REQ-205, the pub.dev part of REQ-202, REQ-203, REQ-204, and the Dart code of the example (REQ-206, no Flutter shell yet).
- **Part B, 2.0.1 only if Part A is green, else 2.0.2**: REQ-197 (Gradle plugin for Android; the Flutter command line part is in Part A), the Maven Central part of REQ-202, the Flutter shell of the example and its Android build (REQ-206 full), and the `flutter-app` CI job.
- Part A is usable without Part B: the Flutter command line runs the same checks.

## 2. Components

| Component | Location | Role | Part |
|---|---|---|---|
| Annotation package `contract_broker_annotations` | `dart/contract_broker_annotations/` | `ContractProvider(name)` const annotation; no dependency, no code that runs; no network; licence BSD-3-Clause (ADR-259) | A |
| CLI package `contract_broker_flutter` | `dart/contract_broker_flutter/` | project check (REQ-200), static analysis of `lib/` (calls, paths, bodies, response reads), client definition `schemaVersion` 1, `publish` (PUT clients), `verify` (app-side check, REQ-021 rules, modes REQ-024, verification run REQ-026) | A |
| Gradle plugin `contract-flutter-gradle-plugin` + `contract-flutter-gradle-marker` | `java/` | thin Gradle wrapper: tasks run the CLI through the Flutter SDK's `dart`; publish after `assembleRelease`, verify before `test` | B |
| Example app `example/flutter-app/` | `example/` | calls the Spring Boot example producer with `http` and with `dio`; Part A: Dart package; Part B: Flutter shell and Android build | A/B |
| Broker | `src/` | no new endpoint, no table; accepts the app clients as the clients of a service (ADR-246); may need a `library` value rule and a name rule check (see step 5) | A |
| Java verify (existing) | `contract-runner` | service build checks the consumers, apps included, with no code change (REQ-199 first half); a test is added | A |

Dependency direction: the CLI depends on the annotation package only through its tests (fixtures); the app depends on the annotation package; the Gradle wrapper depends on nothing but the CLI command line; the broker knows no Dart.

## 3. Data flow

1. Publish (app): `contract_broker_flutter publish` reads `pubspec.yaml`, `contract_broker.yaml` and `lib/**/*.dart`; runs the static analysis (step 4); builds the client definition; `PUT /api/v1/services/{app}/versions/{version}/clients` with the team token from `CONTRACT_BROKER_TOKEN`. Name = pubspec `name`; version = pubspec `version` without `+build` (REQ-198).
2. Service build (existing): `GET /services/{provider}/consumers?environment=E` returns the app's client definition (no deployment, so the latest version); the Java verify compares it with the provider's endpoint definition (REQ-020, REQ-025 rules) and fails by mode (REQ-199 first half).
3. App build: `verify` reads `GET /services/{provider}/endpoints/resolve?environment=E`, compares each resolved call with the endpoint definition (REQ-021, REQ-022 to REQ-028 subset), applies the mode, and posts a verification run to the app's service (`POST /services/{app}/versions/{version}/verifications`, REQ-026). The map and the service page show it (REQ-205).
4. No step runs on a phone (REQ-201). The release build of an app contains no broker address, token or contract text (REQ-196, ADR-251).

## 4. Analysis approach (Dart, static)

- Input: `lib/**/*.dart` under the project root (refuses paths that leave the root; symbolic links outside the root are not followed). Generated `*.g.dart` files are read as they are. No `build_runner`, no `flutter`, no app code run.
- Resolution: `package:analyzer` (`AnalysisContextCollection`, `resolveFile`) gives static types, so the HTTP library is recognised by the type of the receiver (`http.Client`, `Dio`), not by the text.
- Calls (v1): methods `get`, `post`, `put`, `patch`, `delete`, `head`, `request`, `send` of `http.Client` and `Dio`, and `Uri` built from a string literal or a constant string of the same library, or from `Uri.parse`. Any other form is `unresolved` with the reason (REQ-028), never guessed.
- Provider (REQ-196, REQ-014 rule): `@ContractProvider('name')` on the enclosing method or class, the nearest one wins. A call with no provider is `unresolved` with the reason "no provider".
- Path parameters: string interpolation `$id` or `${id}` becomes `{id}` typed as string (int when the variable is typed `int`). Query: literal keys of `queryParameters:`. Headers: literal keys of `headers:`.
- Request body: the argument `body:` or `data:` with a `toJson()` call of a class; the schema comes from the map literal keys of that `toJson()` and the declared field types (`String`, `int`, `double`, `bool`, `List<T>`, nested classes).
- Response: the decoded value (`jsonDecode(response.body)`, or `response.data` of `dio`) passed to `Class.fromJson(...)`; the fields are the literal keys read in that factory (`json['key']`, with `as T` casts for the type); nested classes by recursion. Anything else is listed under `unresolved` fields.
- Output: a client definition `schemaVersion` 1 (wire format of `docs/architecture-plugin.md`, `library` values `dart-http` and `dart-dio`, `providerSource` `annotation`, `schemas` as OpenAPI objects). The `library` value rule is checked in the broker (step 5).

## 5. Comparison of the app build (REQ-021, modes REQ-024)

- The comparison is a port of the rules used by the Java verify, limited to what an app call can break: method and path template exist in the endpoint definition; required path and query parameters are sent; each body field the app sends is accepted and each required field is sent; each response field the app reads exists with a compatible type.
- Shared conformance fixtures: `tests/fixtures/mobile/*.json`, each with an endpoint definition, a client definition and the expected findings. The Dart tests and a Java test (in `contract-core` or `contract-runner`) both run them, so the two comparisons cannot drift apart without a failing test.
- Modes: `fail` by default, `warn`, `ignore`, as REQ-024 (in `contract_broker.yaml`, step 3).
- Broker checks to do in step 5: `check_clients` in `src/definitions.rs` must accept `dart-http` and `dart-dio` if it checks the library name (a test); the service name rule must accept the pubspec name (lower snake case) or refuse it with a clear message; the map and the service page must show a service without endpoints as a consumer (REQ-205, test).

## 6. Build, test, coverage, version, CI

- Toolchain: Dart SDK, latest stable at development, pinned in CI; `environment.sdk` lower bound equal to it. The Flutter SDK is not installed (ADR-253). The Dart SDK 3.14.3 is installed in the owner's home folder for the Part A tests (ADR-260, step 0 of section 11); if the install fails, the Dart tests run in CI only and the report says so.
- Commands (all through `scripts/limited.sh`): `dart format --output=none --set-exit-if-changed .`, `dart analyze --fatal-infos` in each package, `dart test` with `--coverage`, `scripts/dart-coverage.sh --fail-under 85` (new; line coverage of `lib/` of both packages, one decimal), `dart pub publish --dry-run` in each package, `scripts/dart-check.sh` (new: the copies of `LICENSE` equal the root file, the pubspec versions equal `Cargo.toml`, `pubspec.lock` committed for the CLI and the example).
- Feature coverage: `scripts/feature-coverage.sh` also scans `dart/**/test/**/*.dart` and `example/flutter-app/test/**/*.dart` for `// covers: REQ-NNN`.
- Version: `scripts/version.sh` gains `dart/*/pubspec.yaml` and `example/flutter-app/pubspec.yaml` (`version:` line) and the README Dart snippet (ADR-254). `scripts/version.sh check` must pass before the commit.
- Test layout per requirement: see section 8.
- CI (`.github/workflows/build.yml`, Principal Engineer): job `dart` (ubuntu-24.04, Dart SDK by a pinned action, format, analyze, tests with coverage, dry-run publish, `dart-check.sh`, osv-scanner on the `pubspec.lock` files, pinned action); job `pub-dev` at `v*` tags only, after `check` and `dart`, publishes both packages (automated publishing from GitHub, needs the owner's pub.dev publisher, see `docs/business-mobile.md`); Part B: job `flutter-app` (Flutter SDK pinned, `flutter build apk --release` of the example, Gradle plugin tests run in the `java` job). iOS is not built in CI (ADR-255).
- Java: the new Gradle module and its marker join the reactor; the aggregated Java coverage gate (85 %) and the Gradle TestKit rules of ADR-238 apply; the Gradle tests use a stub `dart` (no Flutter SDK needed).
- Workflow changes (quality suite, `scripts/*.sh`, CI jobs, rule 7 and 7b of `AGENTS.md`): `/change-workflow` by the command, because Dart enters the quality suite and the feature-coverage script (see Future work).

## 7. NFR targets (assumptions, to measure at the gate)

- Static check of an app with 200 Dart files and 100 calls: under 30 s with the analyser on a warm cache (assumption).
- Publish of one app client definition: under 5 s on the network, one request; retries 3 times with back-off on network errors and 5xx; request timeout 10 s (same as the Java client).
- Release build: `dart compile exe` of the example with and without the annotation give the same size and no contract text in the binary (test, ADR-251); Part B: the Flutter release APK grows by 0 bytes of contract text (measure in CI).
- Broker: binary growth 0 KB by design (no new code besides the rules of step 5; measure with `scripts/measure.sh` at release).
- Security: the token is read only from `CONTRACT_BROKER_TOKEN` (or the Gradle property from the environment); it is never printed, logged or written to a file; plain HTTP only for `127.0.0.1` (the Java plugin's broker-URL rule, ADR-179); no network call from the annotation package (test: its source imports only `dart:core`).
- Dependencies: licences BSD-3-Clause or MIT only (checked on pub.dev at pin; `dart pub deps --json` and the list in `docs/architecture-quality.md`).
- Licences (ADR-259): `contract_broker_annotations` is BSD-3-Clause with its own `LICENSE`; the command line, the example and the Gradle plugin are GPL-3.0-only with a copy of the root `LICENSE`. The Dart SDK (BSD-3-Clause, a development tool, not in any artefact) is not a dependency of the packages.

## 8. Tests per requirement (`// covers: REQ-NNN` in each test)

- REQ-196: annotation `const` and its `name`; annotation package imports nothing but the SDK; release-build check (`dart compile exe`, grep of the contract text).
- REQ-197 (Part B): Gradle TestKit: the task publish runs after `assembleRelease`, verify before `test`; the command line runs `<flutter.sdk>/bin/dart run contract_broker_flutter publish|verify` in the project root; a missing `flutter.sdk` gives a clear message; the token comes from the environment; a stub `dart` records the arguments.
- REQ-198: a second publish of the same version sends the same request path and the same body; the version without `+build`; a name rule test.
- REQ-199: fixtures in `tests/fixtures/mobile/`: a removed field the app reads fails the Java verify of the service (Java test, first half); a call to a path the service does not expose fails the app `verify` (Dart test, second half); a Rust test publishes an app's clients and reads them back through `consumers`.
- REQ-200: a non-Flutter project stops with the message; a Flutter project without `android/` or `ios/` gets the web and desktop message; Android and iOS folders accepted.
- REQ-201: the CLI has no entry point in the app and no network code in the annotation package (test); no check is in the app's runtime code (static test on the annotation package).
- REQ-202 (Part A): `dart pub publish --dry-run` clean for both packages; the Maven Central part (Part B) is the existing `maven-central` job.
- REQ-203: a Rust test (`tests/`) reads `README.md`, `docs/*.md` (not `releases/`, `ai-docs/`) and `github_page/` sources and finds no "not on Maven Central" statement and the README snippet of the Gradle plugin says Maven Central.
- REQ-204: a Rust test reads `README.md` and finds, in the introduction, an `<img>` with `align="right"` pointing to an existing file of the same picture (`assets/images/splash_readme.png`).
- REQ-205: a Rust test: the map and the service list show an app as a consumer with its name and version.
- REQ-206 (A: Dart code of the example, tests; B: Flutter shell, CI run of the two checks of REQ-199 against the example producer).

## 9. Security model (mobile)

- Assets: team tokens (CI secrets only), the client definitions of the apps (field names read from responses; no data values), the app names.
- Threats: token in the app binary (no token passes to the app: no `--dart-define`, ADR-250); token in files or logs (env only; refused in `contract_broker.yaml`: a key named `token` is an error); tampered dependencies (pinned `pubspec.lock`, osv-scanner in CI); a hostile project path (reads only under the root; no symbolic-link escape); plain HTTP to a remote broker (refused); response to the broker (body limit 413 by the broker, size of an app definition is the same as a service).
- Privacy: no device data leaves a phone; the broker learns field names of the app's responses, which the team publishes on purpose (as for Java callers).

## 10. Risks

- Scope (section 1): split as decided; the command cuts Part B if needed.
- Analyser API changes often (analyzer 14.x): pin, update per release, fixture tests catch changes.
- Two comparison implementations (Java and Dart): shared fixtures (section 5); a drift is a failing test.
- Static reading misses dynamic code (factories, reflection-like maps, code generated by tools not committed): reported as unresolved, documented in the mobile doc.
- Name availability on pub.dev: `contract_broker_annotations` returned 404 on 2026-12-10 (assumption: free); the owner checks at the first publish.
- README float: `align="right"` on an `<img>` in GitHub README HTML is assumed to be kept by GitHub; check after the push; remove the picture if it does not float (REQ-204 rule).
- Flutter SDK not installed: Part B is verified only in CI at first.
- Gradle plugin for Flutter depends on the Flutter Android template (`flutter.sdk` in `android/local.properties`): checked by a stub test; a real run in CI (Part B).

## 11. Ordered steps for the Principal Engineer (Part A first)

0. Toolchain (ADR-260, approved by the owner): install the official Dart SDK 3.14.3 into `$HOME/dart-sdk/3.14.3/` with no admin rights, no system package and no change to shell profiles. Download `dartsdk-linux-x64-release.zip` and `dartsdk-linux-x64-release.zip.sha256sum` from `https://storage.googleapis.com/dart-archive/channels/stable/release/3.14.3/sdk/` into a new empty directory in the session scratchpad (untrusted data: no script runs from it). Compare the zip's SHA-256 with the hash in the `.sha256sum` file; on a mismatch or a failed download stop, leave the Dart tests to CI and say so in the report. Unzip, then check `dart --version` (3.14.3) through the path `<dir>/dart-sdk/bin/dart`. Every Dart build and test runs through `scripts/limited.sh` with `DART_BIN` set to that path. The Flutter SDK and the Android packages are not touched. Before pinning, the Principal Engineer checks that 3.14.3 is still the stable channel's version; a newer stable is a reason to note in the report, not to change the plan.

1. Wording and page (REQ-203): remove the sentence "This release is not on Maven Central ..." from `github_page/index.html` (the page is owned by the Principal Engineer; the release page is regenerated later from `github_page/after release.md`); the Rust test of section 8.
2. README picture (REQ-204): make `assets/images/splash_readme.png` (360 px wide, from `assets/images/splash_screen.png` with ImageMagick `convert`, installed); in the first paragraph of "What the project is", put `<img src="assets/images/splash_readme.png" align="right" width="180" alt="contract_broker splash screen">` at the start of the text on the same line (inline HTML, no blank line); the test of section 8. The splash binary asset is not changed.
3. Dart packages skeleton: `dart/contract_broker_annotations` and `dart/contract_broker_flutter` (pubspec with `environment.sdk`, `LICENSE` (BSD-3-Clause text in the annotation package, a copy of the root in the other two), SPDX header in each `.dart` file (BSD-3-Clause or GPL-3.0-only by package, ADR-259), `analysis_options.yaml` with `lints`), `scripts/dart-check.sh`, `scripts/dart-coverage.sh`; `scripts/version.sh` and `feature-coverage.sh` extended (via `/change-workflow`).
4. Annotation (REQ-196) and its tests; then the CLI: project check and configuration (REQ-200, `contract_broker.yaml` keys `broker`, `service`, `environment`, `mode`, `branch` with default `main`, REQ-016 rule; `CONTRACT_BROKER_TOKEN`), with tests.
5. Broker checks: the `library` and name rules in `src/definitions.rs` and the service rules, the map and service-list test (REQ-205), the consumers test (REQ-199), the test of section 8 in `tests/`. Java verify test with the fixtures (REQ-199 first half).
6. Static analysis (section 4) on fixture apps in `dart/contract_broker_flutter/test/fixtures/` (each with its own `pubspec.yaml` and `pubspec.lock`, resolved offline from a committed `.dart_tool` only if `pub get` cannot run in CI); client definition output; tests for each form and each `unresolved` case.
7. Publish (REQ-198) to a local `HttpServer` mock in the tests; token rule; broker URL rule.
8. Verify (REQ-199 second half): the port of the rules (section 5) with the shared fixtures in `tests/fixtures/mobile/`; the Java test runs the same fixtures; modes; verification run.
9. Example Dart code (REQ-206 part A): `example/flutter-app/` package calling the producer with `http` and `dio`, tests with the fixture server.
10. Dry-run publish, `dart-check.sh`, `dart-coverage.sh --fail-under 85`, `feature-coverage.sh`; CI job `dart` and `pub-dev`.
11. Part B (only if Part A is green): Gradle module and marker (steps of section 8, REQ-197), the Flutter shell of the example, CI job `flutter-app`, the Maven Central part of REQ-202 (existing job).
12. Final gate (VERIFY), then the documenter, commit.

## 12. Future work (for the roadmap)

- iOS build plugin (Xcode, CocoaPods): not in 2.0.1 (business decision); the iOS team runs the CLI.
- Severity on the Dart annotation (parity with REQ-067), external Swagger files for apps, Flutter web and desktop, other HTTP packages (`chopper`, generated clients), reading generated clients as calls.
- Installed-base knowledge (which app version runs on phones) is out of scope.
- Owner: pub.dev publisher and automated publishing for the tag pattern; the first real publish proves it (as REQ-060).
- Documenter (2.0.1): the README licence section names the BSD-3-Clause annotation package and the GPL-3.0-only rest (ADR-259); `docs/architecture-mobile.md` and the changelog carry ADR-259 and ADR-260.
- Workflow change list for `/change-workflow`: `AGENTS.md` rule 7 and 7b (Dart coverage and checks in the quality suite), rule 10 (SPDX header in `.dart`: GPL-3.0-only, BSD-3-Clause in `contract_broker_annotations`, ADR-259), rule 11 (CI jobs), `scripts/version.sh`, `scripts/feature-coverage.sh`, `scripts/dart-check.sh`, `scripts/dart-coverage.sh`, `.claude/skills/clone-workflow/` templates if scripts are listed there.
