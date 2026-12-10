# Code: Flutter apps

The Dart packages, the Gradle plugin of the Android build and the example. Design: [architecture](architecture-mobile.md).

## Layout

| Path | Content |
|---|---|
| `dart/contract_broker_annotations/` | `@ContractProvider`, the only thing an app depends on at run time; BSD-3-Clause |
| `dart/contract_broker_flutter/` | the command line `publish`, `verify`, `scan`; GPL-3.0-only |
| `example/flutter-app/` | two clients (`http`, `dio`) of the example producer. It is a plain Dart package: it has no Flutter shell yet, so the command line (which asks for a Flutter project) does not run on it; its tests use the library |
| `java/contract-flutter-gradle-plugin/`, `java/contract-flutter-gradle-marker/` | the Gradle plugin `name.andrealorenzani.contractbroker.flutter` |
| `tests/fixtures/mobile/` | comparison cases run by both the Dart and the Java rules |

## Modules of the command line

All under `dart/contract_broker_flutter/lib/src/`.

| File | Role |
|---|---|
| `cli.dart` | arguments and exit codes (0, 1 failure, 64 usage) |
| `project.dart`, `config.dart`, `yaml_file.dart`, `branch.dart` | is it a Flutter app for Android or iOS; `contract_broker.yaml`; the branch of the checkout |
| `scan/scanner.dart` | the files of `lib/`, resolved with `package:analyzer`, never run |
| `scan/calls.dart` | finds the calls by the type of the receiver and the `@ContractProvider` around them |
| `scan/url.dart` | a URL as text with holes, turned into a path template and query parameters |
| `scan/schemas.dart`, `scan/response.dart` | schemas from types, `toJson` and `fromJson`; follows a response to the `fromJson` that decodes it |
| `model.dart` | the client definition, the same wire format as the Java plugin |
| `broker.dart` | the REST calls: HTTPS or `127.0.0.1` only, no redirects, retries, token never repeated |
| `check/` | the comparison rules, a port of `ContractValidator.java` and `SchemaCompatibility.java` |
| `publish.dart`, `verify.dart`, `run.dart` | the two commands |

## Build and test

A Dart SDK 3.14.3 or later is needed (`DART_BIN`, or `dart` on the `PATH`, or `~/dart-sdk/<version>/dart-sdk`). The Flutter SDK is not needed.

| Task | Command |
|---|---|
| Licences, headers, lock files, versions, format, analysis, publish dry run | `scripts/dart-check.sh` |
| Tests of both packages and the example, with line coverage | `scripts/dart-coverage.sh --fail-under 85` |
| One test while developing | in the package: `../../scripts/limited.sh dart test test/command_test.dart` |
| The Gradle plugin | `scripts/limited.sh mvn -f java/pom.xml -pl contract-flutter-gradle-plugin -am test` |

CI: job `dart` runs the two scripts and `osv-scanner` on the lock files; job `pub-dev` publishes both packages on a `v*` tag, after the owner has set up automated publishing on pub.dev.

## Conventions

- Anything the reader cannot tell is an `Unresolved` entry with a reason; nothing is guessed.
- A change to a comparison rule is made in Dart and in Java, with a case in `tests/fixtures/mobile/`.
- A problem the user can cause is a `ToolFailure` with a message; the token appears in none.
- `.dart` files carry the licence header of their package.

## Tests

- `test/analysis_test.dart` reads the fixture app `test/fixtures/shop_app/` once and checks every form and every unresolved reason.
- `test/command_test.dart` runs the commands against a recording broker on `127.0.0.1`.
- `test/comparison_test.dart` and `SharedMobileFixturesTest.java` run the shared cases.
- `test/support/app.dart` writes a temporary Flutter project whose packages resolve without the Flutter SDK.
- `annotation_test.dart` compiles a program with and without the annotation and compares the two binaries.
- `FlutterPluginTest.java` runs real Gradle builds with a shell script in the place of `dart` (not on Windows).

## The Gradle plugin

Applied in `android/app`. It runs `<flutter.sdk>/bin/dart run contract_broker_flutter` at the root of the app (`flutter.sdk` from `android/local.properties`, else `dart` of the `PATH`).

| Task | Runs |
|---|---|
| `contractBrokerVerify` | before `test` |
| `contractBrokerPublish` | by hand |
| `contractBrokerPublishRelease` | after a successful `assembleRelease` |

Block `contractBrokerFlutter`: `broker`, `environment`, `mode`, `currentBranch`, `dartExecutable`, `automatic` (also Gradle properties `contractbroker.url`, `.environment`, `.mode`, `.branch`, `.dart`, `.automatic`). The token comes from the environment of the build.

## Limits

- Calls built away from the place that sends them (a request object passed in, `Dio.fetch`, `Dio.download`, headers or query parameters in a variable of another function) are unresolved.
- The base URL of a `Dio` object is not read: paths are compared as written, with the server base paths of the provider's document.
- A response is followed inside the function that makes the call only.
- No Flutter shell of the example and no Android build in CI.
