# Business: hardening and quality (0.4.1)

Version 0.4.1 closes the roadmap items that need no owner decision and no external account, and that can be built and checked on the project's own machines (Docker, JDK, headless Firefox). The requirements are listed in priority order: security and data correctness first, then robustness, then quality and delivery. Items that need a decision or an outside account are listed in [left for later](business-later.md).

## Users

- Operators who run the broker in a team's network: they get stronger sign-in and certificate handling, clearer start-up warnings, and a health route for their load balancer.
- Administrators: they see configuration changes, team removals and reassignments in the history, and can reload a renewed certificate without a restart.
- Teams that use the plugin and the example: they get a checked example run and a plugin that reads Spring Boot 4 projects and can trust an internal certificate authority.
- Maintainers: safer CI (dependency advisories, licences, workflow lint, browser run of the pages).

## Requirements, security and data

- REQ-083 (implemented): `admin user set-password` reads the new password without showing it on the screen; it also accepts a password piped on standard input.
- REQ-084 (implemented): After 5 failed sign-ins for one account within 10 minutes, the broker refuses further sign-ins for that account for 15 minutes; the refusal gives the same answer as a wrong password and is written to the log.
- REQ-085 (implemented): Every connection to a remote database and every node that the Cassandra driver discovers from a contact point follows the TLS rule of REQ-071 unless the operator opted out; the rule is applied in one place for all engines and tested for each engine.
- REQ-086 (implemented): When the database opt-out of REQ-071 is set, the broker writes a warning at start-up saying that the database connection is not encrypted.
- REQ-087 (implemented): At start-up the broker removes the documents and chunks of failed publications that no stored service version refers to, so their database space is given back.
- REQ-088 (implemented): Continuous integration fails when a Rust or Java dependency has any known security advisory, whatever its severity (cargo-deny for Rust, the OSV scanner for Java), or when a Rust or Java dependency has a licence outside the list accepted by the project (cargo-deny and the Java licence check).
- REQ-089 (implemented): The launcher gives the set-up token to the broker it starts in a file that only the operator's account can read, and the broker reads it from that file; the token is never on the command line or in an environment variable, so other local users cannot read it in the process list or the environment.
- REQ-090 (implemented): The audit history (REQ-069) also records every configuration change made on the configuration page or by the command line (who, when, which setting, old and new value; passwords and tokens are never recorded), every team removal and every service reassignment (REQ-081, REQ-082).
- REQ-091 (implemented): An administrator reloads the certificate and key from their configured files on the configuration page, without restarting the broker; a failed reload keeps the current certificate and gives the reason. The reload has no command-line equivalent: it is the one exception to REQ-050.
- REQ-092 (implemented): At start-up the broker writes a warning when the certificate expires within 30 days, and an error when it has expired; the broker still starts.
- REQ-093 (implemented): An administrator sets the Host names accepted by the HTTPS listener and by the loopback plain HTTP listener (REQ-043, REQ-044), and by the launcher; by default only the listener address is accepted, as today, and a reverse proxy that keeps the public Host name is accepted when its name is in the list.
- REQ-094 (implemented): Registration accepts at most 10 attempts per client address per hour and then answers "too many requests"; the 409 answer for a taken name is unchanged.

## Requirements, robustness

- REQ-095 (implemented): The broker serves a health route that answers 200 when it can read its store and 503 when it cannot; it needs no sign-in and gives no details.
- REQ-096 (implemented): The container image declares a health check that calls the health route, so the container engine reports a stuck broker as unhealthy.
- REQ-097 (implemented): When a saved database does not connect, the set-up page shows the reason (for example authentication failed or host unreachable), never a password, token or full connection string.
- REQ-098 (implemented): The settings page does not offer the in-memory store when the listen address is not loopback, because the server refuses it there.
- REQ-099 (implemented): Reads of the Cassandra and DynamoDB stores are paged inside the engine, so one read never loads a whole collection at once; the REST responses do not change.
- REQ-100 (implemented): The Dockerfile pins the base image by digest; the image is rebuilt on the same base until the digest is changed on purpose.
- REQ-101 (implemented): Two broker instances that share one PostgreSQL database serve the same services: a write through one is read through the other.
- REQ-102 (implemented): The Maven plugin reads Spring Boot 4 projects that use the Jackson 3 annotation packages, as it reads Jackson 2 today; a fixture project checks it.
- REQ-103 (implemented): Log lines carry no colour codes when they are written to a file or a pipe; colour is kept on an interactive terminal only.
- REQ-104 (implemented): The libraries of the Maven plugin are relocated so that they cannot clash with the libraries of Maven itself; the plugin still runs in a clean Maven build.
- REQ-105 (implemented): The Maven plugin accepts an optional CA certificate file for a server signed by an internal certificate authority; without it the plugin trusts only the JDK trust store, as today.

## Requirements, quality and delivery

- REQ-106 (implemented): The container image job runs only after the Rust and Java jobs have passed.
- REQ-107 (implemented): Pulls of the database images in continuous integration are retried, up to three attempts.
- REQ-108 (implemented): The workflow file is checked by a linter in continuous integration, so a broken workflow fails the checks before it runs.
- REQ-109 (implemented): The Maven repository cache key changes each month, so dependency versions no longer used are dropped from the cache.
- REQ-110 (implemented): The configuration page, the set-up page, the map, the API page and the history page are run in headless Firefox in continuous integration, including the new page fields; the run fails on a script error or a missing field.
- REQ-111 (implemented): Tests cover the 30-second request header timeout and the refusal of TLS 1.2 clients.
- REQ-112 (implemented): The Rust tests of TLS to MySQL, Redis and Cassandra run against TLS-enabled containers, as well as the plain ones.
- REQ-113 (implemented): A script runs the example producer and consumer against a broker it starts, with the plugin built from the repository, and fails when the consumer does not see the producer's contract.
- REQ-114 (implemented): A script measures the broker read time (p95), the map response time and the plugin analysis time on 500 classes against the targets of the quality requirements, writes the results to the quality document and exits with an error when a target is missed.
- REQ-115 (implemented): A script runs simultaneous writes against Redis and DynamoDB Local and records the retry count and the response time in the quality document; it has no pass or fail threshold.

## Decisions (defaults taken, MINOR)

- The login and registration limits are per account and per address, held by the broker in its store so that several instances share them; the values are the ones in the requirements, with no setting in 0.4.1.
- The health route is open like the other reads, and gives no details, so it reveals nothing that the reads do not.
- The certificate reload is an administrator action; no automatic watch of the files.
- Pinning, retries, cache key and linter choice are technical details left to the Architect and the Principal Engineer; the requirements fix only the behaviour.
- Changes recorded in the history (REQ-090) supersede the earlier REFINE 4 default that a reassignment is not written to the histories.
- Browser checks use headless Firefox only; Safari needs macOS and Chromium is not part of 0.4.1.
- Two items are documentation tasks, not requirements: the plugin documentation states that path parameters are compared by position, and REQ-015 names the `externalSwaggers` setting.
- One TLS crypto provider in the broker's dependencies is a technical task without a requirement.

## Known limitations (after 0.4.1 is built)

- Login and registration limits do not stop an attacker who changes the address; the account limit can delay the administrator too, for 15 minutes.
- The history of configuration changes is kept without a time limit, like the other histories.
- Not built in 0.4.1 (built later: REQ-089 and REQ-091 in 1.0.1, REQ-088 and REQ-108 in 1.1.0): REQ-088 (dependency advisory and licence check in continuous integration), REQ-089 (set-up token kept off the launcher's command line), REQ-091 (certificate reload), REQ-108 (workflow lint). See the [roadmap](roadmap.md).
- Continuous-integration requirements REQ-106, REQ-107 and REQ-109 are verified only from the workflow text and on local stand-ins, not yet by a run of the workflow on GitHub.

## Requirements (1.1.0)

- REQ-173 (implemented): No locked Rust dependency is a yanked version: `Cargo.lock` holds current versions of every crate. The check of REQ-088 reports a yanked version as a failure. Accepted when the lock file has no yanked crate and the check fails on a fixture with a yanked one.
- REQ-175 (implemented): A broker reached over the network refuses MCP clients unless the name or address they use is in the accepted host names, which are the Host names of the HTTPS listener (REQ-093). A refused client gets the same answer as the other routes. Accepted when a test sends a listed Host name and an unlisted one, and only the listed one is served.
- REQ-179 (planned, postponed from 1.1.0): The broker is built with one TLS crypto provider; no second provider is in its dependency tree. Postponed: the Cassandra driver brings a second provider, so the requirement cannot be met yet (see the roadmap). Accepted when the dependency tree of the broker shows one crypto provider crate, checked by the same quality gate as REQ-088.

## Decisions (1.1.0)

- REQ-088 and REQ-108 are in scope for 1.1.0 and implemented in it; the advisory-class gate and the owner's choice of blocking classes stay out (MINOR).
- The yanked-version check is part of the REQ-088 gate (MINOR).

## Requirements (1.2.1, maintenance)

- REQ-194 (implemented): The Java tests pass on the default JDK of the developer's machine, including an early-access JDK (JDK 26 early access today), without changing `JAVA_HOME`; the Java build still produces Java 17 bytecode. The Gradle 8.11.1 test runs on JDK 21 only when the default JDK is 25 or newer, otherwise on the default JDK. Accepted when the Java suite passes on that JDK and on JDK 17 or 21 in the final gate. If a test tool cannot run on one JDK, the limit is stated in the code document, and no test is removed.
- REQ-195 (implemented): The full test suite is simpler to run and finishes faster: the final gate takes less time than in 1.2.0, as the Principal Engineer reports it. No test is removed, skipped or weakened to get there. Accepted when the 1.2.0 and 1.2.1 final-gate times are both recorded and the 1.2.1 time is lower.

## Decisions (PLAN 1.2.1, maintenance; MINOR)

- REQ-179 checked against the build: not delivered (the Cassandra driver still brings a second TLS crypto provider), so it stays `(planned)` with "postponed".
- Stale "planned" wording fixed in the human documents for things delivered: REQ-088, REQ-089, REQ-091, REQ-108 (built in 1.0.1 and 1.1.0), Camel YAML DSL, Camel 3 and camel-ahc (1.0.1), Gradle and Kotlin (1.0.1). `docs/architecture-page.md` (owned by the Architect) still says "planned" for the 1.0.1 loopback change: reported as future work.
- REQ-195 has no numeric target: the owner did not give one; the comparison is with 1.2.0.
- REQ-194 target: the default JDK of the machine; the bytecode stays Java 17 (REQ-029 unchanged).
