# Business notes (AI)

## Index of human docs (managed)

- docs/business.md § Business — L1-11 (11 lines)
- docs/business.md § Purpose and problems solved — L12-17 (6 lines)
- docs/business.md § Parts — L18-22 (5 lines)
- docs/business.md § Users — L23-31 (9 lines)
- docs/business.md § Scope of 0.0.1 — L32-40 (9 lines)
- docs/business.md § Scope of 0.1.0 — L41-48 (8 lines)
- docs/business.md § Key decisions — L49-63 (15 lines)
- docs/business.md § Out of scope (0.0.1) — L64-71 (8 lines)
- docs/business.md § Known limitations (expected) — L72-77 (6 lines)
- docs/business.md § Quality requirements — L78-80 (3 lines)
- docs/business-broker.md § Business: broker — L1-4 (4 lines)
- docs/business-broker.md § What it keeps — L5-12 (8 lines)
- docs/business-broker.md § Who uses it — L13-18 (6 lines)
- docs/business-broker.md § Requirements — L19-37 (19 lines)
- docs/business-broker.md § Security — L38-45 (8 lines)
- docs/business-broker.md § Known limitations (expected) — L46-51 (6 lines)
- docs/business-plugin.md § Business: Maven plugin — L1-4 (4 lines)
- docs/business-plugin.md § Scope of analysis — L5-9 (5 lines)
- docs/business-plugin.md § Requirements — L10-21 (12 lines)
- docs/business-plugin.md § Decisions — L22-26 (5 lines)
- docs/business-plugin.md § Out of scope for the plugin in 0.0.1 — L27-30 (4 lines)
- docs/business-verification.md § Business: verification — L1-4 (4 lines)
- docs/business-verification.md § Requirements — L5-18 (14 lines)
- docs/business-verification.md § Principles — L19-23 (5 lines)
- docs/business-verification.md § Known limitations (expected) — L24-27 (4 lines)
- docs/business-access.md § Business: accounts and roles — L1-4 (4 lines)
- docs/business-access.md § Users and roles — L5-13 (9 lines)
- docs/business-access.md § Requirements — L14-22 (9 lines)
- docs/business-access.md § Decisions — L23-29 (7 lines)
- docs/business-access.md § Known limitations (expected) — L30-36 (7 lines)
- docs/business-ui.md § Business: configuration page — L1-4 (4 lines)
- docs/business-ui.md § What it configures — L5-14 (10 lines)
- docs/business-ui.md § Requirements — L15-19 (5 lines)
- docs/business-ui.md § Decisions — L20-25 (6 lines)
- docs/business-ui.md § Out of scope for 0.1.0 — L26-30 (5 lines)
- docs/business-ui.md § Known limitations (expected) — L31-33 (3 lines)

## Requirement map

- REQ-001..006, REQ-008..009, REQ-031 broker, 0.0.1 (implemented). File: docs/business-broker.md.
- REQ-007, REQ-030 broker, rewritten at 0.1.0 (implemented 0.1.0). File: docs/business-broker.md.
- REQ-010..014, REQ-016..017, REQ-032 plugin, 0.0.1 (implemented). File: docs/business-plugin.md.
- REQ-015 plugin configuration, 0.0.1 implemented; restated at 0.1.0 with the opt-in (implemented, see decisions). File: docs/business-plugin.md.
- REQ-018..028 verification, 0.0.1 (implemented). File: docs/business-verification.md.
- REQ-029 Java quality gates, 0.0.1 (implemented). File: docs/business.md.
- REQ-033..038 accounts and roles (implemented 0.1.0). File: docs/business-access.md. REQ-034 adds "differs from the current one" and the initial-password exemption; REQ-038 keeps the initial account admin / password.
- REQ-039..040 configuration page (implemented 0.1.0). File: docs/business-ui.md.
- REQ-041..042 container image and its publication (implemented 0.1.0). File: docs/business-broker.md. REQ-042 push is proven only at the first v* tag (test reads the workflow file).
- REQ-043..045 HTTPS served by the broker, no plain HTTP off loopback without a certificate, no credential in clear (implemented 0.1.0; REQ-044 adds no self-signed certificate; REQ-045 carries the plugin opt-in exception). File: docs/business-broker.md.
- Next free ID: REQ-046.

## Decisions (0.1.0, with reasons)

- Accounts and the configuration page are in 0.1.0 (user request). They supersede the 0.0.1 out-of-scope items "user accounts and login screens" and "administrator logins".
- Four fixed roles (untrusted, reader, writer, admin) in 0.1.0 (user answer Q1, "four now, custom later"); custom roles are future work.
- Only the web page needs a sign-in (user answer Q2): REST reads stay open. Accepted risk: an untrusted account can read everything the REST API shows. REQ-004 and REQ-006 keep their text.
- One write token per team (user answer Q3, "keep team tokens"); REQ-030 and REQ-031 keep their meaning; the token is created and revoked on the configuration page, shown once.
- HTTPS (user answer, "The broker should be 100% secure, make it serving https if needed"; then "HTTP on localhost only" when no certificate is configured): the broker serves HTTPS when the operator gives it a certificate and key (REQ-043); without them it serves plain HTTP on loopback only and refuses any other address (REQ-044). No self-signed generation (REQ-044). Architecture Q1 is answered by this.
- Plugin option `contractbroker.allowInsecureHttp` kept (user answer, "Keep it"): the plugin refuses plain HTTP to a non-loopback URL unless the user sets it. REQ-015 is restored to its 0.0.1 behaviour and status (implemented). REQ-045 carries the opt-in as the single exception. Reconstruction (MINOR): the exact 0.0.1 wording is not in the docs; REQ-015 now states the 0.0.1 POM rules (the code and its tests already implement them) plus the guard and the option.
- Residual of the opt-in (MINOR, for the PE and architect): without a certificate the broker listens on loopback only, so a remote plain-HTTP plugin reaches a broker only through an intermediary that accepts plain HTTP from the network. The broker itself never accepts a credential in clear from a non-loopback address (REQ-045). Operator and user responsibility.
- Initial administrator (user answer, "admin/password anywhere", risk accepted; replaces the 0.1.0 "no default account" decision, MINOR REQ-038 of the previous answer): while no administrator exists the broker creates `admin` / `password` (role admin), usable from anywhere the broker is reachable; the password must be changed at first sign-in and the account can do nothing else until then (REQ-038). Logged without the password. Known limitation: whoever reaches the broker first can take it.
- Temporary passwords: only an administrator reset makes one; the user cannot use the page until it is changed (REQ-034, MINOR).
- New passwords at least 12 characters, salted slow hash, never in clear (REQ-034, MINOR). The initial password is exempt until changed.
- Registration open to anyone who can reach the broker; a new account is `untrusted` (user request, REQ-033).
- Writer rights: manages teams, write tokens and service grants; admin also manages users and roles (MINOR, REQ-036).
- Disable (not delete) accounts; the last enabled administrator cannot be demoted or disabled (MINOR, REQ-035, REQ-037).
- Configuration page covers runtime configuration only; start-up settings stay environment variables and are shown read-only without secrets (MINOR, REQ-039).
- Container image: Dockerfile, environment-only settings, no credentials (REQ-041). Registry: GitHub Container Registry, tags = version, `latest` for newest release (MINOR, REQ-042). If the registry push is refused by permissions, record it as future work and do not mark REQ-042 implemented.
- Feature coverage: REQ-041 and REQ-042 are covered by Rust tests that read the Dockerfile and the workflow file (MINOR, PE choice). REQ-042 stays implemented; its real registry push is confirmed only by the first v* tag (MINOR, STATUS 0.1.0).
- README (documentation item, not a REQ): title, badges, What the project is, Installation (container option), Usage (with a code example), Documentation (links), License. "Latest changes" and the rest move to a docs document; the poem stays at the end of the License section (rule 5).

## Risks

- The initial `admin` / `password` is public: accepted by the user. Only the forced change protects the broker; a broker reachable before the change can be taken. Documentation should tell operators to change it before exposing the broker.
- Passwords and tokens: HTTPS or loopback (REQ-043 to REQ-045). Residual: no login rate limit (architecture ADR-058); certificate renewal needs a restart; no automatic certificate issuance; the plugin opt-in (above).
- Open registration can fill the account list with untrusted accounts (disable only).
- Untrusted accounts can read the REST API (accepted, Q2).
- Changes on the page take effect at once (no review).
- REQ-042 push unproven until the first v* tag: if the GHCR push is refused by permissions, record it as future work and reopen REQ-042.

## Rejected ideas

- Docker Hub as first registry (needs a separate account): future option.
- Deleting accounts (disable instead, see decisions).
- Editing contract definitions in the page (out of scope; definitions come from the plugin).
- Login for REST reads (Q2 option a) and personal writer tokens for the plugin (Q3 option b): not chosen by the user.
- Sign-in over plain HTTP to non-loopback addresses by the broker (architecture Q1 option A) and the reverse proxy as the only TLS: refused by the HTTPS answer.
- Self-signed certificate generated by the broker for local trials: refused (REQ-044).
- Removing the plugin option `contractbroker.allowInsecureHttp`: refused by the user ("Keep it").
- No initial account (operator creates the first administrator on the command line): replaced by the user's choice of `admin` / `password` anywhere.

## Future work (for the roadmap)

- Custom roles built from a list of rights (Q1 answer), audit log of configuration changes, single sign-on, e-mail confirmation of registration, two-factor sign-in, password policy beyond length, login rate limit.
- Login for REST reads, if the open read API becomes a concern (Q2 accepted the risk for 0.1.0).
- Automatic certificate issuance, certificate reload without restart, a custom CA option for the plugin (0.1.0 uses the Java trust store).
- For the architect (0.1.0, REFINE 3): revise Transport (architecture-security: TLS is no longer only by a proxy; REQ-043/044), ADR-048 (initial account `admin` / `password` again, forced change at first sign-in, no CLI-only creation), ADR-054 (container listens on 0.0.0.0 only with a mounted certificate), ADR-026 scope, the plugin guard (architecture-plugin: now part of REQ-015), the `Secure` cookie rule (always on for the broker's cookies).
- Docker Hub or other registries, multi-architecture images.
- Gradle, Spring Boot 2.x, other HTTP libraries, gRPC/GraphQL, runtime verification (from 0.0.1, unchanged).

## Status

- 0.0.1: all requirements implemented (REQ-001 to REQ-032).
- 0.1.0: PLAN, REFINE 1-3 (HTTPS answer; initial admin kept; HTTP on localhost only; plugin opt-in kept). STATUS (0.1.0, PE report): REQ-007, REQ-030, REQ-033 to REQ-045 implemented; REQ-015 implemented. Verified in docs/business-{access,ui,broker}.md: no `(planned)` line remains in docs/business*.md. Human docs changed: REQ-034 and REQ-042 text (see Requirement map). No question open.
