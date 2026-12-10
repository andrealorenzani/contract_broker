# Business: mobile apps built with Flutter (2.0.1)

Until 2.0.0 the contracts are checked only between services and their Java callers. Mobile apps call the same services, and nothing checked their calls: a change to an endpoint can break an app that is already installed on users' phones. Version 2.0.1 extends the contract testing to apps built with Flutter, for Android and iOS.

Status: implemented, except REQ-206 (example Flutter app, planned: only the Dart code of the example exists, without a Flutter shell or an Android build; left for later by the owner's decision). The Gradle plugin for Android has not yet been tried on a real Flutter app build.

## Users

- **Mobile teams that build with Flutter** (Dart): they add a library to their app, annotate the services the app calls, and run the Flutter command or the Android build, which publishes and checks the contracts.
- **Backend teams** (Spring Boot and Camel services): they see which mobile apps call their services and which app version does, and their build fails when a change breaks a call of a published app.

## Decisions (defaults taken; the owner has no mobile background)

- **Framework**: Flutter only. It is the one cross-platform framework the owner asked for, and it is built on Dart (MINOR). Native Android or iOS apps, React Native and other frameworks are not covered.
- **Library**: a Dart package (the language of Flutter), published on pub.dev, the package site where Flutter teams look for libraries (MINOR).
- **Build tools**: two entry points. The Flutter command line, which every Flutter project uses on Android and iOS alike, and a Gradle plugin for the Android build, so that Android builds run the same steps (MINOR). The iOS build (Xcode) has no plugin in this version: iOS teams run the Flutter command line step.
- **HTTP packages**: the two most used by Flutter apps, `http` and `dio` (MINOR). Other packages are out of scope until asked.
- **Phones never talk to the broker and are never checked on the device.** Checks run on the developer's machine or in CI (MINOR, security). A phone app can be decompiled, so the release build of an app carries no broker address, no token and no contract text.
- **App version**: the version in `pubspec.yaml` without the build number after the `+` (MINOR), the same way the Maven version is used as it is (REQ-032). A rebuild of the same version replaces what was published for it, as for services (REQ-008).
- **Branch rule**: publication from the main branch only by default, as for services (REQ-016) (MINOR).
- **Token**: the team token of REQ-030, read from an environment variable or a command setting, never written in the project files (MINOR).
- **Checks are static**, as for services (REQ-027): the app is not run and no traffic is replayed.
- **Size of this version**: both directions, two build tools and two HTTP packages made it the largest item of the 2.x line. It was built as one version; the split option (REQ-199, first half in 2.0.2) was not needed.

## Requirements

- REQ-196 (implemented): A Dart library lets the developer of a Flutter app annotate each API client, or each call, with the name of the service it calls, as `@ContractProvider` does for Java (REQ-014). The annotation adds nothing to the release build of the app: no broker address, token or contract text.
- REQ-197 (implemented): A Gradle plugin for the Android build and the Flutter command line publish the connections of the app after a build and check them at test time, with the modes of REQ-024 (`fail` by default, `warn`, `ignore`), the token rule of REQ-015 and the branch rule of REQ-016.
- REQ-198 (implemented): An app publishes its connections under its name and the version of `pubspec.yaml`; a rebuild of the same version replaces what was published for it.
- REQ-199 (implemented): Both directions are checked. The build of a service checks the calls of the published apps to that service (as REQ-020), and the build of an app checks its own calls against the services it calls (as REQ-021), with the rules of REQ-022 to REQ-028. Accepted when a change that removes a field the app reads fails the service build, and a call to a path the service does not expose fails the app build.
- REQ-200 (implemented): A Flutter project is analysed for Android and iOS apps. A project that is not Flutter stops the build with a clear message, as REQ-017 does for other Java projects. Web and desktop targets are not tested in this version.
- REQ-201 (implemented): No check runs on a phone and no phone contacts the broker. Checks run on the developer's machine or in CI.
- REQ-202 (implemented): The Dart library is published on pub.dev and the Gradle plugin on Maven Central with the other Java artefacts (REQ-060). Both are published only at a release tag. The owner sets up the pub.dev publisher (external account, see [left for later](business-later.md)).
- REQ-205 (implemented): Mobile apps appear on the interaction map and on the service page as consumers of the services they call, under their name and version, like any other consumer (REQ-055).
- REQ-206 (planned): An example Flutter app in `example/` calls the Spring Boot example service, and the example shows both checks of REQ-199 working, as REQ-061 does for Java.

## Out of scope (2.0.1)

- An Xcode or CocoaPods plugin for iOS builds.
- Flutter web and desktop targets, and testing on devices or emulators.
- Native Android (Kotlin) and iOS (Swift) apps, React Native and other frameworks.
- HTTP packages other than `http` and `dio`.
- Knowing which app versions users still run on their phones.

## Known limitations

- Only calls visible in the Dart code are checked; a URL built at run time from a remote setting is reported as unresolved (REQ-028), not guessed.
- Static checks do not catch a call that is correct in code but fails on a phone, for example because of a network rule of the device.
- The broker does not know which app version is installed on phones: a service change is checked against the apps published, not against the installed base.
- The pub.dev publication and the Gradle plugin publication run only when the owner has set up the accounts; until then the first release cannot publish them.
- The Android Gradle plugin has not yet been tried on a real Flutter app build; it may need changes after that first build.
- The example Flutter app (REQ-206) is planned, so the two checks of REQ-199 have no end-to-end example yet.

## Risks (for the roadmap)

- The Dart tooling changes often; the static reading of Dart code may need upkeep at each Flutter release.
- The Android plugin's first real app build may show gaps (see Known limitations).
