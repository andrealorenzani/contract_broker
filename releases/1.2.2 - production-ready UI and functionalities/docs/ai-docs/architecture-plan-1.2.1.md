# Plan 1.2.1 (architect, PLAN 1st pass, REFINE 1 applied)

Requirements: REQ-194 (Java tests pass on the default JDK 26 early-access, bytecode stays 17), REQ-195 (full test suite simpler and faster, nothing removed, skipped or weakened). Business: `docs/business-hardening.md`. Decisions: ADR-238 (rewritten at REFINE), ADR-239 and ADR-240 (amended), ADR-241 (unchanged) in `ai-docs/architecture-adr.md`. Open questions: none.

## Owner's answers (REFINE 1)
- Speed, option A: every test stays in the gate; no test is moved out, removed, skipped or filtered. The duplicate Rust run (`cargo test` before `scripts/coverage.sh`) is dropped (ADR-239); the owner authorises the edit of the written test rule (AGENTS rule 7, `docs/workflow.md`) through `/change-workflow`. Then measured speed-ups only (ADR-240).
- JDK 26, not the skip of the earlier draft: nothing is skipped. (REFINE 2, later decision, implemented) the Gradle 8.11.1 tests run on the default JDK and move to the installed JDK 21 (`CONTRACTBROKER_TEST_JDK21_HOME`) only when the default JDK is 24 or later, because Gradle 8.11.1 runs on JDK 23 at most; under 24+ the whole test JVM of those tests runs on JDK 21. CI does not install JDK 21 and `build.yml` is unchanged. Without a JDK 21 on a 24+ default JDK the Java gate fails with a message naming the variable.

## Leftovers fixed at PLAN (done by the architect)
- The stale "planned" wording of delivered 1.0.1 to 1.2.0 items in `docs/architecture*.md` and `ai-docs/architecture.md`: replaced with the version only. Left as "planned" on purpose: REQ-179, REQ-194, REQ-195 (the only REQs still planned in `docs/business*.md`), and the historical "planned `0004`" of `docs/architecture-broker.md`.
- The roadmap items "Java tests on the default JDK" (REQ-194) and the speed item (REQ-195) are closed by the Documenter when 1.2.1 is delivered.
- Human docs updated at REFINE 1: `docs/architecture-quality.md` (JDK statement, CI line, speed section), `docs/architecture-build-tools.md` (Tests).

## Findings (evidence, no test was run by the architect)
- Java suite (last local reports in `java/*/target/surefire-reports`, JDK 21 per `ai-docs/code.md`): 35 suites, 103.9 s in total. `GradleBuildIT` 56.5 s (54%). Then `OpenApiReaderTest` 10.9 s, `VerifyMojoTest` 10.7 s, `TrustedCertificatesTest` 9.8 s (spawns `keytool` and waits up to 5 s per call), all others under 4 s.
- `GradleBuildIT` is bound to the `integration-test` phase of `java/contract-gradle-plugin/pom.xml` (execution `gradle-builds`, `**/*IT.java`), so every `mvn verify` runs five Gradle builds with two Gradle versions: `gradle.version` 8.11.1 and `gradle.next.version` 9.8.2. The Gradle distributions are cached in `~/.gradle/contract-broker-testkit`.
- JDK 26: Gradle 8.11.1 runs on JDK 23 at most (owner's statement, REFINE 2; the switch starts at JDK 24); Gradle 9.4.0 is the first release with JDK 26 (Gradle compatibility matrix; release notes 9.4.0). So the 8.11.1 builds cannot run on JDK 26 (expected cause; the Principal Engineer confirms it from the failing log).
- JaCoCo: the pom pins 0.8.16; the JaCoCo change history says 0.8.15 officially supports Java 26. Assumption until the run shows it.
- Rust suite: no timing is recorded anywhere. Cost drivers: (a) the local gate runs all Rust tests twice (`cargo test`, then `scripts/coverage.sh`); CI runs them once (`.github/workflows/build.yml` lines 39-43); (b) `tests/store_conformance/` starts Docker containers (Postgres, MySQL, Redis, DynamoDB, Cassandra) through `testcontainers`; Cassandra start allows 300 s (`containers.rs`); (c) 7 small top-level files of `tests/` each build a test binary, plus `tests/broker` and `tests/store_conformance`; (d) 18 `delivery.rs` tests read files and run `licence-check.sh` and `pull-images.sh` (fake PATH, pause 0).
- Gate today (AGENTS rule 7): fmt, clippy, `cargo test`, `coverage.sh --fail-under 85`, `java-coverage.sh --fail-under 85` (`mvn clean verify`), `feature-coverage.sh`.

## Components and interfaces touched
No production component changes. Touched: `java/contract-gradle-plugin` (`GradleBuildIT`, `StubBroker` if needed), `tests/` (Rust test layout only if measured), `Cargo.toml` `[profile.dev]` (only if measured), `.github/workflows/build.yml` (unchanged: REFINE 2, CI installs no JDK 21), `scripts/coverage.sh` (no change: it already runs one instrumented run), `docs/architecture-quality.md` and `docs/architecture-build-tools.md` (done at REFINE), AGENTS rule 7 and `docs/workflow.md` (through `/change-workflow`).

## Test-suite plan (REQ-195, option A)
1. Baseline first (ADR-240): on the unchanged code, time each gate step and each Rust test binary; run `mvn verify` on the default JDK 26 and record its failures (expected: the 8.11.1 builds). Record the times in `ai-docs/code.md` as the baseline (the code of 1.2.0 and 1.2.1 differ only in documents).
2. One Rust run (ADR-239): the gate runs `scripts/coverage.sh --fail-under 85` as its only Rust test run; `cargo test` leaves the gate sequence. The gate text change goes through `/change-workflow`.
3. One Java run on the default JDK (ADR-241): `java-coverage.sh` runs with `JAVA_HOME` unset in the final gate; one run gives the JaCoCo figure and the REQ-194 pass. If JaCoCo 0.8.16 cannot instrument JDK 26 classes, the final gate runs JDK 21 for the figure and the default JDK for the pass (two runs), and the Principal Engineer reports it.
4. Measured candidates (ADR-240), each kept only with a measured gain and with the same test names and count (`cargo test -- --list` and surefire counts before and after): shared container per engine per test binary; fewer Rust test binaries; `debug = "line-tables-only"` for the dev profile; Maven `-T 1C` in the Java gate; concurrent Gradle builds are excluded.
5. Not allowed: removing `mvn clean`, removing/skipping/filtering/weakening a test, moving a test out of the gate, changing a threshold (85%, 85%, 100%).

## JDK plan (REQ-194, ADR-238)
1. `GradleBuildIT`: 9.8.2 builds run on the default JDK. 8.11.1 builds run on the default JDK when it is 23 or earlier; when the default JDK is 24 or later, the whole test JVM of the 8.11.1 tests runs on JDK 21, home from `CONTRACTBROKER_TEST_JDK21_HOME` (ADR-238, REFINE 2). The test checks that the home is a JDK 21. The JVM mechanism (for example a Maven profile on the JDK range `[24,)` with its own execution) is chosen and verified at step 2. No skip, no `Assumptions`.
2. Missing or wrong variable on JDK 24+: the IT fails with a message naming `CONTRACTBROKER_TEST_JDK21_HOME` and the expected JDK 21; the Java gate fails. Nothing is silently passed. On JDK 23 or earlier the variable is not read.
3. Java bytecode stays 17 (`maven.compiler.release` 17 in `java/pom.xml`, unchanged). Any other JDK 26 failure found by the baseline is fixed in its own module, or its limit is stated in `docs/code-libraries.md`, never by removing the test.
4. Pass criteria: Java suite green on JDK 26 (default, final gate) with JDK 21 set for the 8.11.1 tests; Java suite green on JDK 17 in CI (`build.yml` unchanged, no JDK 21 installed: the 8.11.1 tests run on JDK 17).

## NFR targets (1.2.1)
- Final gate: shorter than the baseline (REQ-195); no numeric target from the owner; reported as measured, with the 1.2.1 and baseline times.
- Thresholds: Rust line coverage 85%, Java line coverage 85%, feature coverage 100%, unchanged.
- Portability: the Linux gate runs; CI on Linux, macOS and Windows unchanged (no CI change at all; the Gradle leg logic is plain Java).
- Security and privacy: no change. No new dependency, crate, tool or network use. JDK 21 is installed locally when needed, not a library. `CONTRACTBROKER_TEST_JDK21_HOME` is a local path, not a secret.
- Reliability: a missing JDK 21 is a visible failure, never a skip.

## Security model
No change. The test kit directory stays `~/.gradle/contract-broker-testkit`. The gate keeps the licence and advisory checks in CI (`cargo deny`, `licence-check.sh`).

## Risks
- The 8.11.1 failure cause is not yet confirmed (expected from the Gradle matrix). Mitigation: step 1 baseline log.
- The TestKit mechanism for running the 8.11.1 build on JDK 21 is unverified. Mitigation: step 2 test; if no mechanism works, the Principal Engineer stops and reports to the architect (no skip allowed).
- JaCoCo 0.8.16 on JDK 26 unproven. Mitigation: ADR-241 fallback (two runs).
- Speed claims unmeasured. Mitigation: ADR-240, measure first; nothing changes without a number.
- Developers on JDK 24 or later without JDK 21 cannot run the Java gate. Stated, accepted by the owner's rule (nothing skipped); on JDK 23 or earlier no JDK 21 is needed.
- The single Rust run hides nothing only if `cargo llvm-cov` exits non-zero on a failing test: it does; verified by the Principal Engineer on the first gate.

## Ordered steps for the Principal Engineer
1. Baseline (no code change): time gate steps and Rust test binaries; `mvn verify` on JDK 26 (default); record the failing list and both times.
2. `GradleBuildIT`: the JDK 21 leg for 8.11.1 (ADR-238), no skip. Test: `mvn -f java/pom.xml -pl contract-gradle-plugin -am -Dtest=GradleBuildIT -Dsurefire.failIfNoSpecifiedTests=false verify` on JDK 26 with `CONTRACTBROKER_TEST_JDK21_HOME` set (both legs green), and with the variable unset (clear failure naming it).
3. Any other JDK 26 failure: fix in its module (tests: the same test names, specific runs only).
4. `build.yml`: unchanged (REFINE 2); CI runs the 8.11.1 tests on JDK 17.
5. Gate: one Rust run through `scripts/coverage.sh --fail-under 85` (ADR-239); the gate text change goes to `/change-workflow`.
6. Measured candidates (ADR-240), one at a time, timed; keep only the gains.
7. Final gate (VERIFY): fmt, clippy, `coverage.sh --fail-under 85`, `java-coverage.sh --fail-under 85` with `JAVA_HOME` unset (ADR-241), `feature-coverage.sh`; report the gate times against the baseline (REQ-195) and the JDK used (REQ-194).
8. Documenter: changelog bullets; close the two roadmap items when delivered.
9. Architect at RELEASE: verify `docs/architecture-quality.md` (JDK statement, speed section) and the gate in `docs/code-architecture.md`.

## Tests per REQ
- REQ-194: `GradleBuildIT` on JDK 26 with the variable set (9.8.2 and 8.11.1 legs green) and with the variable unset (fails, names it); Java suite green on JDK 26 in the final gate; JDK 17 in CI with no JDK 21 installed.
- REQ-195: baseline and final gate times recorded; test-name and count lists equal before and after (no removal); thresholds unchanged.

## Open questions
- none (the owner's answers at REFINE 1 closed the one SEVERE question: all tests stay in the gate).

## Future work (for the owner or later versions)
- AGENTS rule 7 lists `cargo test` in the gate and says no test is skipped to get green: `/change-workflow` drops the duplicate `cargo test` (owner authorised) and states the JDK 24 threshold and the JDK 21 variable for the Gradle 8.11.1 tests.
- A runner such as `cargo nextest` could shorten the Rust run; it is a new tool, so it waits for the measurement.
- Raising the Gradle floor to 9.4.1 would remove the 8.x leg and the JDK 21 need; it changes the plugin's stated Gradle range, an owner decision.
- REQ-195 accepts "1.2.0 time recorded": no 1.2.0 time exists in any log; the Product Manager may accept the baseline of step 1 (same code) as the 1.2.0 figure.
- `releases/` holds only the 0.6.1 snapshot, while `ai-docs/architecture-plan-1.0.1.md`, `-1.1.0.md` and `-1.2.0.md` are still in `ai-docs/`: for the command to check.
