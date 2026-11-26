# Business notes (AI)

## Index of human docs (managed)

- docs/business.md § Business — L1-9 (9 lines)
- docs/business.md § Purpose and problems solved — L10-15 (6 lines)
- docs/business.md § Parts — L16-20 (5 lines)
- docs/business.md § Users — L21-28 (8 lines)
- docs/business.md § Scope of 0.0.1 — L29-37 (9 lines)
- docs/business.md § Key decisions — L38-52 (15 lines)
- docs/business.md § Out of scope (0.0.1) — L53-60 (8 lines)
- docs/business.md § Known limitations (expected) — L61-65 (5 lines)
- docs/business.md § Quality requirements — L66-68 (3 lines)
- docs/business-broker.md § Business: broker — L1-4 (4 lines)
- docs/business-broker.md § What it keeps — L5-12 (8 lines)
- docs/business-broker.md § Who uses it — L13-18 (6 lines)
- docs/business-broker.md § Requirements — L19-32 (14 lines)
- docs/business-broker.md § Security — L33-39 (7 lines)
- docs/business-broker.md § Known limitations (expected) — L40-43 (4 lines)
- docs/business-plugin.md § Business: Maven plugin — L1-4 (4 lines)
- docs/business-plugin.md § Scope of analysis — L5-9 (5 lines)
- docs/business-plugin.md § Requirements — L10-21 (12 lines)
- docs/business-plugin.md § Decisions — L22-26 (5 lines)
- docs/business-plugin.md § Out of scope for the plugin in 0.0.1 — L27-30 (4 lines)
- docs/business-verification.md § Business: verification — L1-4 (4 lines)
- docs/business-verification.md § Requirements — L5-18 (14 lines)
- docs/business-verification.md § Principles — L19-23 (5 lines)
- docs/business-verification.md § Known limitations (expected) — L24-27 (4 lines)

## Requirement map (0.0.1, all implemented)

- REQ-001..009, REQ-030..031 broker (storage, deployments, token writes, reads open, PostgreSQL, REST API, web page, last publish wins, external Swagger attach, per-team tokens, token scope). File: docs/business-broker.md.
- REQ-010..017, REQ-032 plugin (publish after build, static OpenAPI, discovery in six libraries + config, per-call details, @ContractProvider, POM config with team token, main-branch publication, Spring Boot 3.x only, Maven version as is). File: docs/business-plugin.md.
- REQ-018..028 verification (undeclared provider, external Swagger validation, consumer and provider validation, environment-based counterpart, broker unreachable, modes, breaking-change rules, results reported, static only, unresolved calls). File: docs/business-verification.md.
- REQ-029 Java quality gates (JUnit, JaCoCo >= 85, REQ coverage, same version). File: docs/business.md.

## Decisions (with reasons)

- Scope: all listed features in 0.0.1, as the user specified the whole feature for this version. Risk: large first version (see Risks).
- Static verification only: user answer. No replay.
- Write tokens per team, created by a broker administrator and limited to the team's services (REQ-030, REQ-031): user answer (final). Replaces the shared token. No shared write token in 0.0.1.
- External API files (REQ-009): user answer (final). Formats: OpenAPI 3.x and Swagger 2.0 (Swagger converted automatically; conversion may change types or names). The file belongs to the consuming service, stored per consuming service, version and provider. Replaces the earlier "file per provider" wording.
- Maven version published as is, `-SNAPSHOT` included; rebuilding the same version replaces it (REQ-032, REQ-008): user answer (final).
- Plugin configuration (REQ-015), technical behaviour fixed by the Architect and recorded in the requirement: token from env `CONTRACTBROKER_TOKEN` or property `contractbroker.token`; branch from `contractbroker.branch` or `.git/HEAD`; plain HTTP to a non-loopback broker refused unless `contractbroker.allowInsecureHttp=true`. Product reason: the token must not travel unencrypted. Recorded as an addition to REQ-015, not a new requirement.
- Token revocation by the administrator (REQ-030) (MINOR): default, so a leaked team token can be stopped without a new deploy.
- Administrator logins are not in 0.0.1 (MINOR): administration by the broker operators; user accounts and login screens stay out of scope.
- Strict defaults with per-check modes fail/warn/ignore: user answer; unresolved calls default to fail to stay strict (MINOR).
- Publication only from main branch by default (MINOR): avoids feature branches overwriting what other teams see; configurable in the POM.
- Last publish wins for the same service and version (MINOR): keeps development rebuilds simple; trade-off: a version can change silently (listed as known limitation).
- Tokens never stored in clear by the broker (assumption, to be confirmed by the Architect).
- Plugin refuses non-Spring-Boot-3.x projects with a clear message (MINOR, from the user's stated assumption).
- External provider with no Swagger file attached is not validated (REQ-019), but still needs a declaration (REQ-018) (MINOR).
- Verification results are sent by the plugin and stored by the broker (REQ-026): the user asked for them on the web page.
- Feature coverage: planned lines are not counted until STATUS; REQ-029 is a product requirement on the Java side, implemented through java tests annotated `// covers:`.
- External Swagger files in the POM (user-approved change, STATUS 0.0.1): REQ-019 now reads a POM-declared file (`externalSwaggers`) on every build; the POM file wins over the broker file for that service and version; an unusable declared file is a broken contract (REQ-024 mode). Providers without a POM file keep the broker file. REQ-009 last clause aligned. Reason: every build is checked against the file the team declares; implemented per ai-docs/code.md (External file precedence).

## Rejected ideas

- Runtime verification or replay of traffic (user excluded it).
- One shared write token for all pipeline (option a of the earlier question): rejected by the user, any pipeline could publish for any service.
- External identity provider / SSO in 0.0.1 (option c): postponed, future work.
- Gradle, Spring Boot 2.x, other HTTP libraries in 0.0.1 (out of scope; roadmap candidates).
- Editing in the web page (read-only per user).

## Risks

- Large first version (all six libraries, configuration analysis, two-way checks, web page, PostgreSQL, team tokens): high delivery risk. Mitigation for the roadmap: batches in docs/roadmap_tasks.md at release.
- Strict defaults may block teams with many external providers (mitigated by declaration and Swagger attach).
- Static analysis may miss runtime-computed calls (reported as unresolved).
- A leaked team token allows writes for that team's services until revoked (known limitation).

## Open questions

- Resolved: token transport for the plugin (env variable default, property allowed), in REQ-015.

## Future work (for the roadmap)

- Gradle support, Spring Boot 2.x, other HTTP libraries (Apache HttpClient, Retrofit), gRPC/GraphQL.
- Runtime or replay verification, consumer-driven test generation.
- SSO or external identity provider for tokens, web page editing (if asked), administrator login.

## Status

- 0.0.1: all requirements planned (PLAN done; REFINE done with the per-team token answer). REQ-030 and REQ-031 added. REFINE 2 done: REQ-009 (OpenAPI 3.x and Swagger 2.0, per consumer), REQ-015 (technical token/branch/HTTP behaviour), REQ-032 added (Maven version as is). STATUS 0.0.1 (Principal Engineer report): REQ-001 to REQ-032 implemented (32 of 32), marked in docs/business*.md; REQ-009 and REQ-019 changed per the user-approved POM change before marking. No requirement left planned; Future work from the sub-documents goes to the roadmap.
