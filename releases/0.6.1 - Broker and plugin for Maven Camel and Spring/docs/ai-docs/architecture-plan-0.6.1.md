# PLAN 0.6.1 (planned, not built) — encrypt everything

Scope: REQ-015, REQ-041, REQ-043 to REQ-045, REQ-123, REQ-138, REQ-145 to REQ-148 (docs/business-plugin.md, business-broker.md, business-usage.md, business-page.md; rewritten at the 0.6.1 PLAN and REFINE, option B). ADR-169 to ADR-179 in ai-docs/architecture.md. Human docs (updated at this PLAN): docs/architecture-listeners.md, -transport.md, -localhost.md, -certificate.md (new), -security.md (0.6.1 section), plugin, container, start, page, libraries, ui, accounts, quality, index.

## Facts read at the PLAN (code as of 0.6.0, read only)

- `src/transport.rs`: `Mode::{Plain, Tls, Launcher}`; `prepare` decides the mode from the pair (no pair = plain on any address with the peer rule); `REMOTE_API` allow-list, `open_to_other_machines`, `token_calls_only` (ADR-118); `plain_router_with` picks the router by peer.
- `src/transport/local_cert.rs`: `ensure(folder, now)` makes the launcher's ECDSA P-256 non-CA certificate (`launcher.crt`, `launcher.key`), rcgen 0.14.10 (`crypto`, `pem`, `ring`); reads back with `x509-parser` 0.18.1; key written with `settings::write_private`.
- `src/transport/certificate.rs`: `Expiry` and `ExpiryState` (Valid, Expiring at 30 days, Expired) are only reported (`report_expiry`, `app.rs`), not refused.
- `src/settings.rs`: `HTTP_LISTEN_ENV` = `CONTRACTBROKER_HTTP_LISTEN` (remote plain allowed today); `resolve` picks each value by flag, environment, file, default; `DEFAULT_LISTEN` 127.0.0.1:8080.
- `src/config.rs`: `Command::{Serve, Health, Admin, Config}`; no certificate command. `ServeArgs.http_listen` doc says "token calls and reads for other machines" (to change).
- `src/session.rs`: cookie always `Secure` (ADR-062), unchanged.
- `Dockerfile`: `CONTRACTBROKER_LISTEN=0.0.0.0:8443`, TLS paths, `HEALTHCHECK` = `contract_broker health`; no plain setting.
- `scripts/example-run.sh`: starts `serve --listen 127.0.0.1:<port>` (plain today) and sed-replaces `http://127.0.0.1:8080` in the example POMs; not run by CI (the CI `example` job only compiles the POMs).
- `tests/browser/broker.sh` and `launcher.sh`: `serve --listen 127.0.0.1:<port>` (plain today); CI job `browser` runs Firefox with `npx playwright test --project=firefox` against `http://127.0.0.1:<port>`.
- Java: `java/contract-broker-client/.../BrokerAddress.java` (`parse` accepts http and https; `isPlainToAnotherMachine`, `isLoopback` accepts localhost, `[::1]` and 127.x); `AbstractContractMojo.java` line 96 `allowInsecureHttp` property and line 191 warning (plugin warns, does not refuse).
- Tests that use plain HTTP to non-127.0.0.1 hosts (to change): `java/contract-maven-plugin/src/test/.../ConfigurationTest.java` lines 60, 65, 156, 163; `java/contract-broker-client/src/test/.../BrokerClientTest.java` lines 190, 208; `TrustedCertificatesTest.java` line 152 (`http://localhost`). Rust: `tests/broker/transport.rs` (plain tests and the outward-address test), `tests/broker/support.rs`, `tests/broker/instances.rs`, `tests/measure.rs` (`transport::serve`), `tests/store_conformance/tls.rs`.
- No new crate is needed (cargo tree: rcgen, x509-parser, time, clap, rustls, tokio-rustls already present).

## Ordered steps for the Principal Engineer

Write tests together with the code; run the suite once at the end (rule 7). Each step names its REQ tests (`// covers: REQ-NNN`).

Batch A — broker listeners and start-up (Rust)
1. **Mode model** (REQ-043, REQ-044, REQ-147; ADR-169, ADR-170): in `src/transport.rs` replace the plain-without-pair mode. Modes: `Tls` (main listener, any address, pair required), `Plain` (only `127.0.0.1:<port>`, loopback peers only), `Launcher` (unchanged). `prepare` refuses no pair and a half pair. Settings: a plain address that is not `127.0.0.1` (flag, environment, file, or an old 0.4.0 value) stops the start with a message (`src/settings.rs`, `src/config.rs`: `ServeArgs.http_listen` doc). Tests: address rules in `tests/broker/transport.rs` (accept `127.0.0.1:<port>`; refuse `127.0.0.2`, `::1`, `localhost`, `0.0.0.0`, `::`, LAN address, `::ffff:127.0.0.1`); a main listener on a non-loopback address with a pair is accepted; no pair stops the start with a message that names both files and `contract_broker certificate`; `src/settings/tests.rs` for the file value.
2. **Default pair** (ADR-172): when no pair is set by file, environment or flag, use `broker.crt` and `broker.key` in the settings `tls` folder if both exist; otherwise refuse. Explicit settings win. Test: a temporary settings folder with and without the pair.
3. **Expiry** (ADR-172): a certificate past its end stops the start with the command and `--force` named; 30 days or less are logged. Change `report_expiry` in `src/app.rs` to refuse Expired at start-up. Tests: `src/transport/certificate.rs` tests with a certificate whose end is in the past (generated in the test).
4. **Peer rule** (REQ-044, REQ-045; ADR-171): delete `REMOTE_API`, `open_to_other_machines` and `token_calls_only` (ADR-118). On the plain listener a connection from a non-loopback peer is closed at accept, before any HTTP. Host check (ADR-071) kept for loopback peers. HSTS only on `Tls`. Tests: `tests/broker/transport.rs` (`a_real_connection_from_a_network_address...` becomes "closed without a response"; loopback peer gets every route, including sign-in and set-up; no HSTS on plain; `Cookie` still `Secure`).
5. **Main listener always HTTPS** (REQ-043, REQ-145; ADR-170): `Tls` serves every route; remove the 0.4.0 token listener semantics (`http_listen` is only the loopback plain listener). Tests: every route answers over TLS 1.3; a plain request to the HTTPS port fails; a TLS 1.2-only client is refused (existing tests kept).

Batch B — the certificate command (Rust)
6. **Generator** (REQ-146; ADR-173, ADR-180): generalise `transport::local_cert` into one generator with parameters (names, days, basic constraints, signer, output paths, overwrite). The launcher keeps its exact parameters (ECDSA P-256, non-CA, self-signed, names `localhost`, `127.0.0.1`, `::1`, 365 days, reuse rules). The command makes two certificates: the authority (CA true, critical; key certificate signing and CRL signing; no names; common name `contract_broker local CA`; 3650 days) and the server certificate (CA false; digital signature; server authentication; SANs exactly the names; `--days`; signed with the authority's key). Both ECDSA P-256; 16-byte positive serials; not-before one hour before now. Key files created new with mode `0600` on Unix before writing (`create_new` plus mode, or `write_private`); files created new; a failure removes the files of the run. Renewal: reuse the authority while valid longer than the new server certificate, else make a new one and report it.
7. **Command** (REQ-146; ADR-173, ADR-174, ADR-180): `contract_broker certificate [--name]... [--days N] [--ca PATH] [--ca-key PATH] [--certificate PATH] [--key PATH] [--force]` in `src/config.rs` (clap) and dispatch in `src/app.rs`. Defaults: names `localhost`, `127.0.0.1`; 365 days; `tls/ca.crt`, `tls/ca.key`, `tls/broker.crt`, `tls/broker.key` in the settings folder (create `tls` with mode `0700` on Unix). Validation: DNS names (labels 1 to 63, no leading or trailing `-`, at most 253 characters) or IP addresses; at most 20 names; days 1 to 825. Without `--force` the command stops if any of the four files exists. With `--force` the server pair is replaced and the authority reused or replaced (see the generator). Output: the four paths, names, end dates, whether the authority was reused; no key content. Tests (`tests/broker/certificate.rs`, new, `// covers: REQ-146`): name and day rules; default paths; PEM content; both keys PKCS#8 ECDSA P-256; authority CA true with key certificate signing; server certificate not a CA, SANs equal the names, validity equals the days, signed by the authority; key modes `0600`; refusal without `--force`; renewal reuses a valid authority and replaces an expiring one; a TLS 1.3 rustls client whose trust anchor is `ca.crt` connects to `localhost` and `127.0.0.1` through the server pair and is refused for another name (possible now that the server is a leaf); `serve` loads the server pair and not the authority.
8. **Health** (ADR-170): `contract_broker health` keeps probing the main listener over HTTPS with the configured certificate (`src/health.rs`); test in `tests/broker/health.rs` runs with a pair.

Batch C — the plugin and the client library (Java)
9. **Broker-URL rule** (REQ-015, REQ-145; ADR-175): in `contract-broker-client` `BrokerAddress.parse`: `https://` to any host; `http://` only to the literal host `127.0.0.1`; any other `http://` throws `IllegalArgumentException` with the rule's message. Remove `isPlainToAnotherMachine`; keep a `isPlainLoopback` check for the once-per-build note. Tests (new `BrokerAddressTest`, `// covers: REQ-015` and `REQ-145`): https any host ok; `http://127.0.0.1:<port>` ok; `http://localhost`, `http://[::1]`, `http://10.0.0.5`, `http://broker` refused.
10. **Plugin** (REQ-015): `AbstractContractMojo` logs once per build for `http://127.0.0.1` ("the team token travels without encryption on this machine"); `contractbroker.allowInsecureHttp` is ignored and a set value logs a warning. Tests in `ConfigurationTest` (lines 60, 65, 156, 163 updated: `localhost` refused, `127.0.0.1` accepted, the note appears once).
11. **Client tests** (REQ-105, REQ-145): `BrokerClientTest` (lines 190, 208: use `127.0.0.1` or expect the refusal) and `TrustedCertificatesTest` (line 152: `https://localhost` with the test CA). Decorations use the same parser (no new code).

Batch D — harnesses, examples, scripts, container (all)
12. **Test harnesses** (ADR-177): `tests/broker/support.rs`, `instances.rs`, `tests/measure.rs`, `tests/store_conformance/tls.rs`: every broker started with a pair made by rcgen in the test; a plain listener only where the test is about plain behaviour. `tests/browser/broker.sh` and `launcher.sh`: start `serve` with a pair made by `contract_broker certificate` in the test folder, main HTTPS on one port and `--http-listen 127.0.0.1:<port>` for the Firefox run (keeps the Secure-cookie check over plain loopback in Firefox); `playwright.config.js` base URL stays plain loopback.
13. **Example run** (REQ-123; `scripts/example-run.sh`, not in CI): make the pair with the command, start `serve --listen 127.0.0.1:<https port> --http-listen 127.0.0.1:8080`; the example POMs keep `http://127.0.0.1:8080` (plain loopback, accepted by the rule). Manual run only: note in the handover.
14. **Container** (REQ-041, REQ-147; ADR-179): the Dockerfile keeps `CONTRACTBROKER_LISTEN=0.0.0.0:8443` and the TLS paths, adds no plain setting. Test (`tests/broker/transport.rs`, Dockerfile test): no `CONTRACTBROKER_HTTP_LISTEN` in the image, no key or certificate copied, start without mounted files stops (unit test of the start-up checks; Docker is not run in the suite).
15. **Documentation tests** (REQ-123, REQ-148): a Rust test (`tests/usage_steps.rs`, new, `// covers: REQ-123` and `REQ-148`) reads `README.md` and `docs/usage-*.md` and checks: the HTTPS start steps in the order of REQ-148 (MySQL with Docker, the certificate command, `serve` over HTTPS on `127.0.0.1`, sign-in and password change, team and token, plugin with `https://` and `caCertificate`, decorations, `mvn install`); one line that plain HTTP is accepted only to `127.0.0.1`; no `openssl`. The documents are written by the Documenter before this step (the documenter runs after the architect and after the engineer's code; the test passes when they exist).
16. **Project page** (REQ-138): `tests/project_page.rs` checks the statements of the Security section of REQ-138 against the page source that holds the section. The page is regenerated at release (after this development), so REQ-138 is implemented only at that release (assumption; the engineer names the source file).

Batch E — feature coverage and gate
17. Annotate every REQ above with `// covers: REQ-NNN` in the tests named; run `scripts/feature-coverage.sh` at the end; the Product Manager sets the statuses to (implemented) at STATUS (not by the engineer).

## Tests per REQ (summary)

| REQ | Test (file) |
|---|---|
| REQ-015 | Java: `BrokerAddressTest`, `ConfigurationTest` (http to 127.0.0.1 accepted with one note; others refused; `allowInsecureHttp` ignored) |
| REQ-041 | Dockerfile test: no plain setting, TLS paths, no key copied, no certificate copied |
| REQ-043 | `transport.rs`: main listener with a pair on a non-loopback address; every route over TLS 1.3 |
| REQ-044 | `transport.rs`: address rules; loopback peer gets every route; non-loopback peer closed; no HSTS on plain |
| REQ-045 | `transport.rs` and `session.rs`: passwords and cookies only on HTTPS or loopback; cookie `Secure` in every mode; Java: refusal of remote `http://` |
| REQ-123 | `usage_steps.rs`: one-line exception, HTTPS steps, no `openssl` |
| REQ-138 | `project_page.rs`: Security section statements (release) |
| REQ-145 | `transport.rs` (no remote plain), Java (`BrokerAddressTest`), container test |
| REQ-146 | `tests/broker/certificate.rs` (new): names, days, authority CA flag, leaf not CA, SAN, key modes, no overwrite, renewal, chain trust by a rustls client with `ca.crt` as anchor, wrong name refused |
| REQ-147 | `transport.rs` and `settings`: no pair stops, remote plain address stops, expired pair stops, default pair used |
| REQ-148 | `usage_steps.rs`: order of the start steps |

## Architecture decisions (ADR-169 to ADR-179, detail in ai-docs/architecture.md)

ADR-169 plain HTTP only on `127.0.0.1`, opt-in; ADR-170 HTTPS main listener everywhere, no start without a pair; ADR-171 peer rule by connection (ADR-101, ADR-118 superseded); ADR-172 pair resolution (default pair, expiry refused, remote plain setting refused); ADR-173 the certificate command (rcgen, no overwrite; its single CA-marked form superseded by ADR-180); ADR-174 validity 365 default, 825 maximum; ADR-175 one broker-URL rule in `contract-broker-client`; ADR-176 plain listener off unless set, no default port; ADR-177 test harnesses use HTTPS with a generated pair; ADR-178 session cookie unchanged, Safari to verify; ADR-179 container HTTPS only; ADR-180 authority (`tls/ca.crt`, CA) plus a server certificate signed by it (`tls/broker.crt`), `serve` loads the server pair only, clients trust the authority (REFINE 1, user decision).

## Security

- Certificate and key: created with mode `0600` (Unix) before any byte; never overwritten without `--force`; the key never leaves the broker's machine; the command writes no trust store.
- The authority is a CA (REQ-146, ADR-180): its key signs for any name and is never given to `serve`; the server key is the only key `serve` reads. The risk is stated in the security document.
- Plain listener: loopback only (bind and peer check); Host check (ADR-071).
- Expired certificate stops the start (no silent downgrade); no TLS 1.2 (unchanged, ADR-059).
- Client check: one rule in `contract-broker-client`; `allowInsecureHttp` ignored, so no flag re-opens plain HTTP.
- Supply chain: no new crate; `rcgen` and `x509-parser` reused.

## NFR targets (0.6.1; assumptions unless measured)

- Start-up with the default pair: under 0.5 s on the reference machine (assumption, not measured).
- Certificate command: under 1 s (assumption).
- HTTPS keep-alive throughput: no more than 10 % below the 0.6.0 figure in `docs/architecture-measures.md` (assumption; compare at release with `tests/measure.rs`; not a gate).
- TLS handshake: one ECDSA P-256 signature per new connection (assumption: a few milliseconds; to measure); the 10 s handshake timeout and 1024 connections unchanged.

## Crates (0.6.1)

No new crate. Used by the command: `rcgen` 0.14.10 (`crypto`, `pem`, `ring`; MIT or Apache-2.0), `x509-parser` 0.18.1 (MIT or Apache-2.0), `time` 0.3, `clap` (existing). Java: no new dependency.

## Risks

1. Breaking change in a patch version (user's target): existing setups on plain HTTP from other machines (the container without mounts, pipelines with `http://`, the example run, the README steps) stop until a pair exists and the URL is `https://`. Release notes must say so.
2. Safari may refuse the `Secure` cookie over `127.0.0.1` plain HTTP (ADR-178). Verify on a Mac before release. If it fails, sign-in in Safari needs HTTPS: a product decision (REQ-045 and REQ-123 rewritten), not made by the engineer.
3. Browsers may refuse the server certificate signed by the authority (ADR-180). The authority is not in the browser store, so browsers still warn and the user accepts the exception, as before; verify Chrome, Firefox and Safari acceptance at build. The authority key is the trust root: a leak needs a new authority and a new `caCertificate` file on every client (ADR-180).
4. Windows: owner-only key not enforced by the code (default ACL of the profile; check at build).
5. Expiry after 365 days stops the broker at the next start (ADR-172): operators renew with `certificate --force`. Release notes say so.
6. Docs drift: 0.4.0 to 0.6.0 documents mention plain HTTP on remote machines; the Documenter updates them (listed in the index).
7. Example run and browser job change: the example script is manual only; CI browser job depends on the Firefox run with `--http-listen`.

## Deviations and decisions taken by the architect (TECHNICAL)

- Plain listener off by default, no default port (ADR-176; the business note left the port to the architect).
- Expiry refused at start (ADR-172): 0.1.0 to 0.6.0 only logged it; the business risk text already says the broker stops.
- Default pair in the settings folder (ADR-172): the command's output is found without a setting; REQ-147 "names the missing files" is met.
- `localhost` and `::1` are not accepted for plain HTTP (business MINOR question, decided as the user's answer: `127.0.0.1` only).

## Impact on Docker, examples and CI

- Docker: the image keeps its ports, paths and health check; it gains no plain setting; the operator mounts the server pair only (`tls.crt`, `tls.key`; the authority is not needed in the container); without mounted files it stops (step 14). Docker is not run by the suite.
- Plugin: `caCertificate` points to `tls/ca.crt` (the authority), not to the server certificate; the POM does not change when the server certificate is renewed.
- README and usage steps (REQ-148): `caCertificate` is `tls/ca.crt`; the steps name the four files; the browser exception is accepted once for the server certificate.
- Examples: the POMs keep `http://127.0.0.1:8080` (plain loopback, accepted); `scripts/example-run.sh` changes (step 13, manual run only: it makes the pair with the command and needs no `caCertificate`; the CI `example` job compiles the POMs and is unchanged).
- CI (`.github/workflows/build.yml`): the `browser` job starts the broker through `tests/browser/broker.sh` (step 12); the Rust and Java jobs run the new tests (steps 1 to 11, 15, 16); no workflow file changes; the `version` and docs checks run as before.
- Owner: the documenter updates README and `docs/usage-*.md` to the HTTPS steps (REQ-148) before step 15 runs.

## Future work

- Certificate form on the configuration page (after HTTPS is the only way to the page).
- Certificate renewal command beyond `--force`; trusted certificates (external account, out of scope).
- Safari decision if the cookie check fails (above).
