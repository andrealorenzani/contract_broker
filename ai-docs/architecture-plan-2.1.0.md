# Architecture plan 2.1.0 (owner: architect; archived in the 2.1.0 release snapshot)

Requirements REQ-207 to REQ-223 (planned, `docs/business-verification.md`, `business-certificates.md`, `business-navigation.md`, `business-plugin.md`, `business-usage.md`). Decisions ADR-261 to ADR-273 in `ai-docs/architecture-adr.md`. No new crate and no new Java dependency: `rcgen`, `rustls`, `x509-parser`, `sha2`, ASM and the existing Jackson stay.

REFINE (owner's answer, option (b)): every contract plugin (Maven, Gradle, Flutter Gradle) is off by default and has its own enabling switch, named the same in all of them (`contractbroker.skip`, ADR-265).

## 1. Fit and split

Five independent areas; each can stop without the others:

| Area | REQs | Main code | Risk |
|---|---|---|---|
| A. Certificate chain, form, upload | 212, 213, 214 | `src/transport/`, `src/api/certificates.rs`, `templates/config_certificates.html` | medium: keys cross the wire |
| B. Contract rules, EXPECTED, standard annotations | 207 to 211 | `java/contract-core`, `contract-analysis`, `contract-annotations`, `contract-runner` | medium: rules change verdicts |
| C. Plugins off by default (Maven, Gradle, Flutter Gradle) | 218 | `java/contract-maven-plugin`, `contract-gradle-plugin`, `contract-flutter-gradle-plugin`, `example/*/pom.xml` | low; breaking for users who relied on the default, in every plugin |
| D. Navigation: team tree, API table, endpoint list | 215 to 217 | `src/navigation.rs` (new), `src/web.rs`, `templates/teams.html`, `templates/api.html`, store | medium: a new table in three engines |
| E. Documentation and local stack | 219 to 223 | `deploy/local-stack/` (new), `docs/usage-*.md`, README (documenter) | low |

Order of the PE (section 8) follows the dependencies: C before E (the guides use the switch), A and B independent, D needs the store change first.

## 2. Components and boundaries

- **Broker, TLS**: `transport::local_cert` (generator, shared with the launcher) and `transport::issue` (renewal) write the server file `tls/broker.crt` as the leaf followed by the authority (2.1.0). `transport::certificate::load_pair` already reads every certificate of the file, leaf first, so `serve` is unchanged. New `transport::chain` (pure): splits and parses a PEM chain, tells whether the chain ends in a self-issued certificate (complete) or not (incomplete), and checks key against certificate.
- **Broker, certificate API**: `api::certificates` adds the optional fields to `make` (REQ-213) and the route `POST /api/v1/admin/certificates/upload` (REQ-214). Both use the admin session, CSRF and Origin checks of the other admin routes.
- **Broker, navigation**: new `src/navigation.rs` (pure, no I/O): builds the team tree (team, microservice, API, endpoint, callers), the API table rows and the endpoint callers by path template (port of the Java `PathTemplate` rules, same test fixtures). `web.rs` renders them as server-rendered HTML; no script.
- **Broker, store**: one new table `api_state` (service, API name, digest, changed time) in every engine; written in the publish transaction.
- **Java, contract-core**: `Check.PROVIDER_NOT_DEFINED` (status WARN); `SchemaCompatibility` reads the EXPECTED marker; the breaking-change rule (REQ-025) also fails the removal of a field that the previous definition flags EXPECTED.
- **Java, contract-analysis**: `SchemaBuilder` reads the standard not-null annotations (existing `isRequiredConstraint`, extended to the fixed list of section 4) and `@ContractExpected`; `ClientAnalyzer` takes `@ContractExpected` on consumer response fields.
- **Java, contract-annotations**: new annotation `@ContractExpected` (CLASS retention, like `@ContractProvider`).
- **Java, contract-runner**: `VerifyRunner.checkProviders` emits the WARN finding instead of the silent info log for a provider with no broker definition and no build file.
- **Java, contract-maven-plugin**: `contractbroker.skip` (`AbstractContractMojo`) defaults to `true`; the publish and verify goals return without work while it is set.
- **Java, contract-gradle-plugin**: the extension `contractBroker` gets `Property<Boolean> skip`, convention from the Gradle property `contractbroker.skip`, default `true`; `contractBrokerPublish` and `contractBrokerVerify` get `onlyIf { !skip }` (reported as SKIPPED).
- **Java, contract-flutter-gradle-plugin**: the extension `contractBrokerFlutter` gets `Property<Boolean> skip`, same name and default; the hooks on `test` and on the release build run only when `!skip && automatic` (`contractbroker.automatic` keeps its name and default `true`).
- **Dart command line** `contract_broker_flutter`: a command run by hand or by CI, not a plugin; no switch (TECHNICAL).

## 3. Data flow

1. Certificate chain: `make` or `renew` or `upload` → files `tls/broker.crt` (leaf + authority, or leaf + uploaded chain) and `tls/broker.key` → `reload` or start → `load_pair` → TLS handshake sends the whole file's certificates. The configuration page reads the same file: `chain::status` gives complete or incomplete, with the last certificate's subject.
2. Verification: consumer build → `checkProviders`: provider definition found → `compare` (as today); not found and not declared external with a file → one WARN finding per provider (`PROVIDER_NOT_DEFINED`), build passes; the finding is stored with the run and shown on the service page (REQ-168) as a warning, not counted in the badge (`pairs()` counts `Fail` only).
3. Publication: publish → `import_endpoints` stores the definition; in the same transaction the digest of each API (SHA-256 of the canonical JSON of its operations, grouped by tag) is compared with `api_state`; a difference sets the changed time to the publish time.
4. Navigation: `/teams` → `navigation::tree` reads teams, services, their API groups (tags, REQ-167 grouping in `swagger`) and the callers (`clients_of`); `/api` → `navigation::api_rows`; `/apis/{service}/{api}` → `navigation::endpoints` with `callers_of` matched per endpoint.
5. Switch: each plugin reads its `skip` before any broker call; a skipped build makes no request to the broker.

## 4. Decisions in short (details in ADR-261 to ADR-273)

- WARN check `PROVIDER_NOT_DEFINED` (ADR-261).
- Mandatory input = provider's `required` (from `@NotNull`-like constraints and `required = true`); optional omission and unread-field removal are the existing rules, now tested and documented (ADR-262).
- Standard not-null annotations, fixed list: `jakarta.validation.constraints` and `javax.validation.constraints` `NotNull`, `NotBlank`, `NotEmpty`; `org.jetbrains.annotations.NotNull`; `org.springframework.lang.NonNull`; `javax.annotation.Nonnull` (ADR-263).
- EXPECTED: `@ContractExpected` on a response field; marker `x-contract-expected: true` in the provider's definition and in the client definition (additive, `schemaVersion` stays 1) (ADR-264).
- Plugin switches, all off by default (ADR-265): Maven `-Dcontractbroker.skip=false` or `<contractbroker.skip>false</contractbroker.skip>` in the POM properties; Gradle `-Pcontractbroker.skip=false` or `contractBroker { skip = false }`; Flutter Gradle `-Pcontractbroker.skip=false` or `contractBrokerFlutter { skip = false }`. The Dart command line has no switch.
- Chain in one file, leaf first then authority; `serve` unchanged; no chain file setting (ADR-266).
- Upload: JSON with PEM text, no multipart; refused on plain HTTP; written atomically, then reloaded; previous files restored when the reload fails (ADR-267).
- Tree with `details`/`summary` (no script), reassignment form for administrators kept in the tree (ADR-268).
- `changed` computed at publish time into `api_state`; history before 2.1.0 filled once at start-up (ADR-269).
- Endpoint list page `/apis/{service}/{api}`; API name is the tag, or the service name for untagged operations (ADR-270).
- Local stack: `deploy/local-stack/` with `compose.yaml`, `.env.example`; the certificate is made on first start into a named volume; image `mysql:26.10` (latest GA on 2026-12-17) (ADR-271).
- CI guide: one job per plugin used by the team, condition on the release branch name pattern `release*`; the switch is passed only there (ADR-272).
- Guides: `docs/usage-local-stack.md`, `docs/usage-ci-release.md`, `docs/usage-mcp.md`, `docs/usage-api.md` (ADR-273).

## 5. NFR targets (assumptions, to measure at the gate)

- Handshake: one more certificate (about 600 bytes) per connection; no measurable change.
- Team tree, API table and endpoint list: under 300 ms for 200 services, 10 APIs each, 20 endpoints each (assumption); the API table reads `api_state` only (indexed by service and API).
- Publish: digests cost one pass over the definition (under 20 ms for a 1 MB definition, assumption).
- Verification: no extra broker call per provider (the existing definition lookup is reused).
- Upload body limit 256 KiB per request; each PEM field at most 64 KiB.

## 6. Security model (changes)

- The key of an upload crosses the wire only on the HTTPS main listener. The upload route answers `403` on the loopback plain listener (a key never crosses plain HTTP, even on loopback).
- The key is validated in memory (parse, key matches certificate, not expired, no read entry for other accounts on Unix and Windows as REQ-150); it is written only after validation, to a temporary file created with mode `0600` (Windows: owner-only access list), then renamed.
- The key is not returned by any route, not logged, not in the audit record (REQ-090).
- Form fields are escaped by `rcgen` (distinguished-name values); country must be two letters; the validity keeps 825 days maximum (REQ-146).
- The chain fix does not change trust: clients still trust `ca.crt` (business note).
- The team tree and the endpoint list show names only (no secret); reads stay open as before (REQ-004).

## 7. Tests per requirement (`// covers: REQ-NNN`)

- REQ-207: a consumer call to a provider with no definition and no build file gives one WARN finding, the verify goal passes, the badge does not count it; a provider with a definition gives no WARN.
- REQ-208: a consumer that omits an optional input passes; omitting a `@NotNull` input fails; the consumer sends the required input and the response data it reads, and the verdict is pass.
- REQ-209: a provider that removes a response field no consumer reads passes; removing a field a consumer reads fails (REQ-025).
- REQ-210: `@ContractExpected` on a consumer response field makes the provider's removal fail; on a provider response field, the removal against the previous definition fails; each standard annotation of the list makes its input mandatory.
- REQ-211: the usage document (`docs/usage-decoration.md`) states both rules, the EXPECTED flag and `@NotNull`, and lists the standard annotations of section 4 (test reads the file).
- REQ-212: `chain` tests with root, intermediate and leaf: the file holds three certificates in order; a TLS client trusting only the root connects; a leaf-only file is incomplete on the page.
- REQ-213: form with only host names creates a certificate; an empty host list is refused; optional fields appear in the issued subject.
- REQ-214: matching upload accepted; mismatched key, expired certificate and unreadable key each refused with the reason; loopback plain listener refuses it.
- REQ-215: two teams and one service without team: the tree has each level, the `No team` group lists the service.
- REQ-216: three APIs give three rows; the changed time of an API changed in version 2 is the publish time of version 2.
- REQ-217: two consumers of one endpoint are both listed on that row only.
- REQ-218: for each plugin, a build with no parameter runs no goal (Maven mojo returns, Gradle tasks SKIPPED, Flutter hooks not added); with the switch set to `false` it runs; the example POMs run without a command-line parameter; a Maven test reads the default value; a Gradle test (TestKit) and a Flutter test check the skipped and enabled tasks.
- REQ-219 to REQ-223: tests read `README.md` and the guides: the chapter after `Usage`, each link resolves, the compose file defines the broker and MySQL with the stated tag and no key file exists in the repository, the CI guide has the job, the three switch forms and the release condition, the MCP guide names every MCP operation, the API guide names every route family.
- Superseded tests (REQ-073, REQ-076, REQ-077, REQ-080 skip part, REQ-187 endpoint link) change with the new pages.

## 8. Ordered steps for the Principal Engineer

1. C: Maven `AbstractContractMojo.skip` default `true`; Gradle `skip` on `ContractBrokerExtension` with the `onlyIf` on both tasks; Flutter `skip` on `ContractBrokerFlutterExtension` with the hook condition; the example POMs `example/consumer`, `example/producer`, `example/camel-consumer`, `example/camel-producer` set `<contractbroker.skip>false</contractbroker.skip>` in their `<properties>`; the example Flutter app has no Android build in the repository, so nothing is changed there; tests (REQ-218).
2. B: `Check.PROVIDER_NOT_DEFINED` in Java and Rust name lists; WARN in `checkProviders`; tests (REQ-207). Then `@ContractExpected`, the standard list, `SchemaBuilder` and `ClientAnalyzer` markers, `SchemaCompatibility` and breaking rule; tests (REQ-208 to REQ-210). Then `docs/usage-decoration.md` is edited by the documenter; the test reads it (REQ-211).
3. A: `transport::chain`; generator and renewal write leaf + authority; upload-chain writes; status shows complete or incomplete; tests (REQ-212). Then form fields (REQ-213), then upload route and page script for the file picker (text only) (REQ-214).
4. D: migration `0012_api_state.sql` in `migrations/sqlite`, `postgres`, `mysql`; kv and memory engines; publish hook; start-up fill of `api_state` in batches of 50 services; `src/navigation.rs`; pages; redirect `/teams/{team}`; tests (REQ-215 to REQ-217); update the superseded tests.
5. E: `deploy/local-stack/compose.yaml` and `.env.example`; test of the compose file (REQ-220).
6. The documenter writes the guides and the README chapter (REQ-219, REQ-221 to REQ-223) from section 4 and the names of the code (routes, MCP operations in `src/mcp.rs`); the PE tests read them (after the documenter's step).
7. VERIFY (final gate, `docs/` read by tests): fmt, clippy, `coverage.sh`, `java-coverage.sh`, `dart-check.sh` (no Dart change), `feature-coverage.sh`.

## 9. Risks

- Browser and assistant acceptance of the chain is checked by hand at the release (as REQ-045 and REQ-123); a test covers the served chain.
- Existing `tls/broker.crt` files hold the leaf only: the page shows them incomplete until a renewal (`--force` or the page's renew) writes the chain; the authority key is kept, so clients keep their file.
- Users of any of the three plugins who relied on the default stop publishing and checking after 2.1.0 until they set the switch: one release-note item per plugin for the documenter (Maven: `-Dcontractbroker.skip=false`; Gradle: `-Pcontractbroker.skip=false`; Flutter Gradle: `-Pcontractbroker.skip=false`).
- The publish-time digest needs the start-up fill for history; a failure there leaves changed times at the first publication (shown as such).
- Container deployments with a mounted leaf-only file show incomplete; the operator must mount the chain (documented in the local stack guide).
- Migration of teams' CI: every CI job that relied on publication or verification by default needs the switch; the CI guide lists the three forms.

## 10. Future work (for the roadmap)

- EXPECTED flag in the Dart annotation library (Java only at 2.1.0).
- Search over the API table and the team tree (out of scope).
- Chain-file setting or separate chain path, if a deployment needs it (not needed by REQ-212).
- A Gradle example project in `example/` (none in the repository) to exercise the Gradle switch end to end.
